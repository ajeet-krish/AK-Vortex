#pragma once
#include "lbm_types.hpp"
#include "eos.hpp"
#include <algorithm>
#include <cmath>
#include <vector>

// ==========================================================================
// Compressible LBM: Hybrid Double Distribution Function (HDDF)
// f_i carries momentum (D2Q9, MRT collision)
// g_i carries total energy (D2Q9, SRT collision)
// EOS couples pressure to density and temperature.
// Reference: He et al. (1998), Shi et al. (2006),
//            Marié et al. (2009), Pradhan (2017).
// ==========================================================================

// Lattice sound speed squared (D2Q9)
constexpr double CS_SQ = 1.0 / 3.0;

// ------------------------------------------------------------------
// Compressible equilibrium: modified f_i^eq with EOS coupling
// f_i^eq = w_i * rho * (1 + 3*e.u + 4.5*(e.u)^2 - 1.5*u^2)
//        + w_i * delta_p * (4.5*|e_i|^2 - 3)
// where delta_p = p - rho*cs^2.
// The correction preserves mass (sum_i correction_i = 0) while adding
// the thermodynamic pressure to the stress tensor:
//   sum(f_i^eq * e_ia*e_ib) = rho*u_a*u_b + p*delta_ab
// Reference: Shi et al. (2006), Pradhan (2017).
// ------------------------------------------------------------------
inline double compute_equilibrium_compressible(int i, double rho, double u, double v,
                                               double p) {
    double edotc = cx[i] * u + cy[i] * v;
    double u2 = u * u + v * v;
    double ei2 = cx[i] * cx[i] + cy[i] * cy[i];  // |e_i|^2
    double f_eq_base = weights[i] * rho * (1.0 + 3.0 * edotc
                      + 4.5 * edotc * edotc - 1.5 * u2);
    double delta_p = p - rho * CS_SQ;
    double f_eq_correction = weights[i] * delta_p * (4.5 * ei2 - 3.0);
    return f_eq_base + f_eq_correction;
}

// ------------------------------------------------------------------
// Energy equilibrium: g_i^eq for total energy distribution
// g_i^eq = w_i * E * (1 + 3*(e_i.u) + 4.5*(e_i.u)^2 - 1.5*u^2)
// where E = rho*cv*T + 0.5*rho*(u^2+v^2) is the total energy density.
// This standard form preserves sum(g_i^eq) = E (energy conservation).
// EOS coupling enters through the MRT collision on f_i, not g_i.
// ------------------------------------------------------------------
inline double compute_energy_equilibrium(int i, double rho, double E,
                                         double u, double v) {
    double edotc = cx[i] * u + cy[i] * v;
    double u2 = u * u + v * v;
    return weights[i] * E * (1.0 + 3.0 * edotc
           + 4.5 * edotc * edotc - 1.5 * u2);
}

// ------------------------------------------------------------------
// Temperature from total energy and velocity
// T = (E - 0.5*rho*(u^2+v^2)) / (rho*cv)
// ------------------------------------------------------------------
inline double compute_temperature_compressible(double rho, double E,
                                               double u, double v,
                                               const IdealGasEOS& eos) {
    double u2 = u * u + v * v;
    return eos.temperature(rho, E, u2);
}

// ------------------------------------------------------------------
// Macroscopic variables from coupled f and g distributions
// rho = sum(f_i)
// jx  = sum(f_i * cx_i),  jy = sum(f_i * cy_i)
// E   = sum(g_i)
// T   = (E - 0.5*rho*u^2) / (rho*cv)
// p   = rho * R * T
// ------------------------------------------------------------------
inline void compute_macros_compressible(const double* f_node, const double* g_node,
                                        const IdealGasEOS& eos,
                                        double& rho, double& u, double& v,
                                        double& T, double& E, double& p) {
    rho = 0.0;
    double jx = 0.0, jy = 0.0;
    for (int i = 0; i < 9; ++i) {
        rho += f_node[i];
        jx  += f_node[i] * cx[i];
        jy  += f_node[i] * cy[i];
    }
    if (rho < 1e-15) {
        rho = 1.0; u = 0.0; v = 0.0; T = 1.0;
        E = eos.total_energy(1.0, 0.0, 0.0, 1.0);
        p = eos.pressure(1.0, 1.0);
        return;
    }
    u = jx / rho;
    v = jy / rho;

    E = 0.0;
    for (int i = 0; i < 9; ++i) {
        E += g_node[i];
    }

    double u2 = u * u + v * v;
    T = eos.temperature(rho, E, u2);
    p = eos.pressure(rho, T);
}

// ------------------------------------------------------------------
// Positivity limiter: ensure rho > 0 and T > 0 after collision
// Clamp density and redistribute distribution values proportionally.
// ------------------------------------------------------------------
inline void apply_positivity_limiter(double* f_node, double* g_node,
                                     const IdealGasEOS& eos,
                                     double& rho, double& u, double& v,
                                     double& T, double& E, double& p) {
    // Clamp density: if rho < 0.01, scale all f_i proportionally
    if (rho < 0.01) {
        if (rho < 1e-15) {
            // Reset to reference state
            for (int i = 0; i < 9; ++i) {
                f_node[i] = weights[i] * 0.01;
            }
        } else {
            double scale = 0.01 / rho;
            for (int i = 0; i < 9; ++i) {
                f_node[i] *= scale;
            }
        }
        rho = 0.01;
        u = 0.0;
        v = 0.0;
    }

    // Recompute velocity from (possibly clamped) f_i
    rho = 0.0;
    double jx = 0.0, jy = 0.0;
    for (int i = 0; i < 9; ++i) {
        rho += f_node[i];
        jx  += f_node[i] * cx[i];
        jy  += f_node[i] * cy[i];
    }
    if (rho < 1e-15) rho = 1e-15;
    u = jx / rho;
    v = jy / rho;

    // Clamp temperature: if T < 0.01, adjust g_i to enforce floor
    E = 0.0;
    for (int i = 0; i < 9; ++i) {
        E += g_node[i];
    }
    double u2 = u * u + v * v;
    T = eos.temperature(rho, E, u2);

    if (T < 0.01) {
        double E_target = eos.total_energy(rho, u, v, 0.01);
        double E_current = E;
        double delta_E = E_target - E_current;
        // Redistribute delta_E across g_i using weights
        for (int i = 0; i < 9; ++i) {
            g_node[i] += weights[i] * delta_E;
        }
        E = E_target;
        T = 0.01;
    }

    p = eos.pressure(rho, T);
}

// ------------------------------------------------------------------
// Compressible MRT collision on f_i + SRT collision on g_i
// f_i uses MRT with compressible equilibrium (EOS-coupled)
// g_i uses SRT with energy equilibrium
// tau_g = 0.5 + Pr * (tau_f - 0.5) ensures Pr = mu/mu_th = nu/alpha
// ------------------------------------------------------------------
inline void compressible_mrt_collide(double* f_node, double* g_node,
                                     double rho, double u, double v,
                                     double T, double E, double p,
                                     const MRTParams& mrt,
                                     double tau_f, double tau_g,
                                     const IdealGasEOS& eos) {
    // --- MRT collision on f_i with compressible equilibrium ---
    double f0 = f_node[0], f1 = f_node[1], f2 = f_node[2];
    double f3 = f_node[3], f4 = f_node[4];
    double f5 = f_node[5], f6 = f_node[6], f7 = f_node[7], f8 = f_node[8];

    // Forward transform: compute non-conserved moments
    double e   = -4*f0 - f1 - f2 - f3 - f4 + 2*(f5 + f6 + f7 + f8);
    double eps =  4*f0 - 2*(f1 + f2 + f3 + f4) + (f5 + f6 + f7 + f8);
    double qx  = -2*f1 + 2*f3 + f5 - f6 - f7 + f8;
    double qy  = -2*f2 + 2*f4 + f5 + f6 - f7 - f8;
    double pxx =  f1 - f2 + f3 - f4;
    double pxy =  f5 - f6 + f7 - f8;

    double jx = rho * u;
    double jy = rho * v;
    double usq = u * u + v * v;

    // Compressible equilibrium moments
    // The EOS correction C_i = w_i * delta_p * (4.5*|e_i|^2 - 3) contributes
    // +6*delta_p to e_eq and -6*delta_p to eps_eq (computed from MRT forward transform).
    // Other moments (pxx, pxy, qx, qy) are unchanged by the correction.
    double delta_p = p - rho * CS_SQ;
    double e_eq   = -2.0 * rho + 3.0 * rho * usq + 6.0 * delta_p;
    double eps_eq =  rho - 3.0 * rho * usq - 6.0 * delta_p;
    double qx_eq  = -jx;
    double qy_eq  = -jy;
    double pxx_eq = rho * (u * u - v * v);
    double pxy_eq = rho * u * v;

    // Relax non-conserved moments
    e   -= mrt.s_bulk  * (e   - e_eq);
    eps -= mrt.s_bulk  * (eps - eps_eq);
    qx  -= mrt.s_normal * (qx  - qx_eq);
    qy  -= mrt.s_normal * (qy  - qy_eq);
    pxx -= mrt.s_shear * (pxx - pxx_eq);
    pxy -= mrt.s_shear * (pxy - pxy_eq);

    // Inverse transform: construct f_i from moments
    f_node[0] = (1.0/9.0)*rho + (-1.0/9.0)*e + (1.0/9.0)*eps;
    f_node[1] = (1.0/9.0)*rho + (-1.0/36.0)*e + (-1.0/18.0)*eps
              + (1.0/6.0)*jx + (-1.0/6.0)*qx + (1.0/4.0)*pxx;
    f_node[2] = (1.0/9.0)*rho + (-1.0/36.0)*e + (-1.0/18.0)*eps
              + (1.0/6.0)*jy + (-1.0/6.0)*qy + (-1.0/4.0)*pxx;
    f_node[3] = (1.0/9.0)*rho + (-1.0/36.0)*e + (-1.0/18.0)*eps
              + (-1.0/6.0)*jx + (1.0/6.0)*qx + (1.0/4.0)*pxx;
    f_node[4] = (1.0/9.0)*rho + (-1.0/36.0)*e + (-1.0/18.0)*eps
              + (-1.0/6.0)*jy + (1.0/6.0)*qy + (-1.0/4.0)*pxx;
    f_node[5] = (1.0/9.0)*rho + (1.0/18.0)*e + (1.0/36.0)*eps
              + (1.0/6.0)*jx + (1.0/12.0)*qx
              + (1.0/6.0)*jy + (1.0/12.0)*qy
              + (1.0/4.0)*pxy;
    f_node[6] = (1.0/9.0)*rho + (1.0/18.0)*e + (1.0/36.0)*eps
              + (-1.0/6.0)*jx + (-1.0/12.0)*qx
              + (1.0/6.0)*jy + (1.0/12.0)*qy
              + (-1.0/4.0)*pxy;
    f_node[7] = (1.0/9.0)*rho + (1.0/18.0)*e + (1.0/36.0)*eps
              + (-1.0/6.0)*jx + (-1.0/12.0)*qx
              + (-1.0/6.0)*jy + (-1.0/12.0)*qy
              + (1.0/4.0)*pxy;
    f_node[8] = (1.0/9.0)*rho + (1.0/18.0)*e + (1.0/36.0)*eps
              + (1.0/6.0)*jx + (1.0/12.0)*qx
              + (-1.0/6.0)*jy + (-1.0/12.0)*qy
              + (-1.0/4.0)*pxy;

    // --- SRT collision on g_i with energy equilibrium ---
    double inv_tau_g = 1.0 / tau_g;
    for (int i = 0; i < 9; ++i) {
        double g_eq = compute_energy_equilibrium(i, rho, E, u, v);
        g_node[i] -= inv_tau_g * (g_node[i] - g_eq);
    }
}

// ------------------------------------------------------------------
// Subsonic characteristic inflow boundary condition (x = 0)
// Prescribe rho, u, v, T from stagnation / freestream conditions.
// Compute f_i and g_i from equilibrium at the given state.
// ------------------------------------------------------------------
inline void compressible_bc_inflow(LBMCapabilities& sys,
                                   double u_inflow, double T_inflow,
                                   const IdealGasEOS& eos) {
    // Inflow conditions: rho ~ 1.0 (reference), u = u_inflow, v = 0
    double rho_in = 1.0;
    double p_in = eos.pressure(rho_in, T_inflow);
    double E_in = eos.total_energy(rho_in, u_inflow, 0.0, T_inflow);

    for (int y = 0; y < NY; ++y) {
        int idx = node_index(0, y);
        double* f_node = &sys.f[idx * 9];
        double* g_node = &sys.g_energy[idx * 9];

        for (int i = 0; i < 9; ++i) {
            f_node[i] = compute_equilibrium_compressible(i, rho_in, u_inflow, 0.0, p_in);
            g_node[i] = compute_energy_equilibrium(i, rho_in, E_in, u_inflow, 0.0);
        }

        sys.mach_field[idx] = eos.mach_number(u_inflow, 0.0, T_inflow);
        sys.temp_field[idx] = T_inflow;
    }
}

// ------------------------------------------------------------------
// Non-reflective outflow boundary condition (x = NX-1)
// Extrapolate rho, u, v, T from interior node x = NX-2.
// ------------------------------------------------------------------
inline void compressible_bc_outflow(LBMCapabilities& sys,
                                    const IdealGasEOS& eos) {
    for (int y = 0; y < NY; ++y) {
        int idx = node_index(NX - 1, y);
        int idx_in = node_index(NX - 2, y);
        double* f_node = &sys.f[idx * 9];
        double* g_node = &sys.g_energy[idx * 9];
        const double* f_in = &sys.f[idx_in * 9];
        const double* g_in = &sys.g_energy[idx_in * 9];

        for (int i = 0; i < 9; ++i) {
            f_node[i] = f_in[i];
            g_node[i] = g_in[i];
        }

        sys.mach_field[idx] = sys.mach_field[idx_in];
        sys.temp_field[idx] = sys.temp_field[idx_in];
    }
}

// ------------------------------------------------------------------
// South inflow BC for compressible flow (y = 0)
// Prescribe rho, u=0, v=v_inflow, T.
// ------------------------------------------------------------------
inline void compressible_bc_south_inflow(LBMCapabilities& sys,
                                         double v_inflow, double T_inflow,
                                         const IdealGasEOS& eos) {
    double rho_in = 1.0;
    double p_in = eos.pressure(rho_in, T_inflow);
    double E_in = eos.total_energy(rho_in, 0.0, v_inflow, T_inflow);

    for (int x = 0; x < NX; ++x) {
        int idx = node_index(x, 0);
        double* f_node = &sys.f[idx * 9];
        double* g_node = &sys.g_energy[idx * 9];

        for (int i = 0; i < 9; ++i) {
            f_node[i] = compute_equilibrium_compressible(i, rho_in, 0.0, v_inflow, p_in);
            g_node[i] = compute_energy_equilibrium(i, rho_in, E_in, 0.0, v_inflow);
        }

        sys.mach_field[idx] = eos.mach_number(0.0, v_inflow, T_inflow);
        sys.temp_field[idx] = T_inflow;
    }
}

// ------------------------------------------------------------------
// West inflow BC for compressible flow (x = NX-1)
// Flow enters from the right boundary in the -x direction.
// ------------------------------------------------------------------
inline void compressible_bc_west_inflow(LBMCapabilities& sys,
                                        double u_inflow, double T_inflow,
                                        const IdealGasEOS& eos) {
    double rho_in = 1.0;
    double p_in = eos.pressure(rho_in, T_inflow);
    double E_in = eos.total_energy(rho_in, -u_inflow, 0.0, T_inflow);

    for (int y = 0; y < NY; ++y) {
        int idx = node_index(NX - 1, y);
        double* f_node = &sys.f[idx * 9];
        double* g_node = &sys.g_energy[idx * 9];

        for (int i = 0; i < 9; ++i) {
            f_node[i] = compute_equilibrium_compressible(i, rho_in, -u_inflow, 0.0, p_in);
            g_node[i] = compute_energy_equilibrium(i, rho_in, E_in, -u_inflow, 0.0);
        }

        sys.mach_field[idx] = eos.mach_number(-u_inflow, 0.0, T_inflow);
        sys.temp_field[idx] = T_inflow;
    }
}

// ------------------------------------------------------------------
// North outflow BC for compressible flow (y = NY-1)
// Extrapolate from y = NY-2.
// ------------------------------------------------------------------
inline void compressible_bc_north_outflow(LBMCapabilities& sys,
                                          const IdealGasEOS& eos) {
    for (int x = 0; x < NX; ++x) {
        int idx = node_index(x, NY - 1);
        int idx_in = node_index(x, NY - 2);
        double* f_node = &sys.f[idx * 9];
        double* g_node = &sys.g_energy[idx * 9];
        const double* f_in = &sys.f[idx_in * 9];
        const double* g_in = &sys.g_energy[idx_in * 9];

        for (int i = 0; i < 9; ++i) {
            f_node[i] = f_in[i];
            g_node[i] = g_in[i];
        }

        sys.mach_field[idx] = sys.mach_field[idx_in];
        sys.temp_field[idx] = sys.temp_field[idx_in];
    }
}

// ------------------------------------------------------------------
// East outflow BC for compressible flow (x = 0)
// Extrapolate from x = 1.
// ------------------------------------------------------------------
inline void compressible_bc_east_outflow(LBMCapabilities& sys,
                                         const IdealGasEOS& eos) {
    for (int y = 0; y < NY; ++y) {
        int idx = node_index(0, y);
        int idx_in = node_index(1, y);
        double* f_node = &sys.f[idx * 9];
        double* g_node = &sys.g_energy[idx * 9];
        const double* f_in = &sys.f[idx_in * 9];
        const double* g_in = &sys.g_energy[idx_in * 9];

        for (int i = 0; i < 9; ++i) {
            f_node[i] = f_in[i];
            g_node[i] = g_in[i];
        }

        sys.mach_field[idx] = sys.mach_field[idx_in];
        sys.temp_field[idx] = sys.temp_field[idx_in];
    }
}

// ------------------------------------------------------------------
// Compute Mach number field at all nodes
// Returns vector<double> of Mach numbers (size NX*NY)
// ------------------------------------------------------------------
inline std::vector<double> compute_mach_field(LBMCapabilities& sys,
                                              const IdealGasEOS& eos) {
    std::vector<double> mach(NX * NY, 0.0);
    for (int y = 0; y < NY; ++y) {
        for (int x = 0; x < NX; ++x) {
            int idx = node_index(x, y);
            if (sys.obstacle[idx]) {
                mach[idx] = 0.0;
                continue;
            }
            double rho, u, v, T, E, p;
            compute_macros_compressible(&sys.f[idx * 9], &sys.g_energy[idx * 9],
                                        eos, rho, u, v, T, E, p);
            mach[idx] = eos.mach_number(u, v, T);
        }
    }
    return mach;
}

// ------------------------------------------------------------------
// Initialize compressible fields from equilibrium at T_ref, u=0, v=0
// E = rho * cv * T_ref, f_i = f_i^eq(1, 0, 0, p_ref)
// ------------------------------------------------------------------
inline void initialize_compressible(LBMCapabilities& sys,
                                    const IdealGasEOS& eos,
                                    double T_ref, double u_ref = 0.0,
                                    double v_ref = 0.0) {
    int n_nodes = NX * NY;
    double rho_ref = 1.0;
    double p_ref = eos.pressure(rho_ref, T_ref);
    double E_ref = eos.total_energy(rho_ref, u_ref, v_ref, T_ref);

    for (int n = 0; n < n_nodes; ++n) {
        if (sys.obstacle[n]) continue;
        double* f_node = &sys.f[n * 9];
        double* g_node = &sys.g_energy[n * 9];

        for (int i = 0; i < 9; ++i) {
            f_node[i] = compute_equilibrium_compressible(i, rho_ref, u_ref, v_ref, p_ref);
            g_node[i] = compute_energy_equilibrium(i, rho_ref, E_ref, u_ref, v_ref);
        }
        sys.mach_field[n] = eos.mach_number(u_ref, v_ref, T_ref);
        sys.temp_field[n] = T_ref;
    }
}
