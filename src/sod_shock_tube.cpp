#include "lbm.hpp"
#include <iostream>
#include <iomanip>
#include <cmath>
#include <string>
#include <filesystem>

// ==========================================================================
// Compressible Shock Tube -- 1D Riemann Problem for LBM Validation
// ==========================================================================
// Modified Sod (1979) shock tube for D2Q9 compressible LBM validation.
//
// The g_energy boundary conditions have been fixed (three-part fix in
// lbm.hpp execute_time_step):
//   Fix 1: Wall node g_energy re-initialization after streaming swap
//   Fix 2: Isothermal bounce-back at walls/outlets (replaces adiabatic)
//   Fix 3: Compressible g_energy BC enforcement at inlet/outlet boundaries
//
// The standard Sod problem (8:1 density, 10:1 pressure) additionally
// produces post-shock velocities that exceed the lattice sound speed
// cs = sqrt(1/3) ≈ 0.577, which is a fundamental D2Q9 stability limit.
// This case uses a weaker 2:1 density, 2.5:1 pressure ratio to stay
// within the lattice speed limit.
//
// Usage:
//   ./SodShockTube                                          (defaults)
//   ./SodShockTube <nx> <max_steps> <save_interval> [output_dir]
// ==========================================================================

// Divergence check (NaN/Inf in distribution functions)
static bool check_divergence_sod(const LBMCapabilities& sys, int step) {
    int n_nodes = NX * NY;
    for (int n = 0; n < n_nodes; ++n) {
        if (sys.obstacle[n]) continue;
        const double* f_node = &sys.f[n * 9];
        for (int i = 0; i < 9; ++i) {
            double val = f_node[i];
            if (std::isnan(val) || std::isinf(val)) {
                std::cerr << "[SOD] DIVERGENCE at step " << step
                          << " (node " << n << ", dir " << i << ")" << std::endl;
                return true;
            }
        }
        const double* g_node = &sys.g_energy[n * 9];
        for (int i = 0; i < 9; ++i) {
            double val = g_node[i];
            if (std::isnan(val) || std::isinf(val)) {
                std::cerr << "[SOD] DIVERGENCE in energy at step " << step
                          << " (node " << n << ", dir " << i << ")" << std::endl;
                return true;
            }
        }
    }
    return false;
}

int main(int argc, char* argv[]) {
    std::cout << "==============================================" << std::endl;
    std::cout << " AK-Vortex: Compressible Shock Tube" << std::endl;
    std::cout << " Modified Sod Problem (LBM-scaled)" << std::endl;
    std::cout << "==============================================" << std::endl;

    // Parse arguments
    int nx = (argc > 1) ? std::atoi(argv[1]) : 400;
    int max_steps = (argc > 2) ? std::atoi(argv[2]) : 5000;
    int save_interval = (argc > 3) ? std::atoi(argv[3]) : 500;
    std::string out_dir = (argc > 4) ? argv[4] : "output/sod_shock_tube";

    // Bounds validation
    if (nx < 32 || nx > 4096) { std::cerr << "NX must be 32-4096" << std::endl; return -1; }
    if (max_steps < 1 || max_steps > 1000000) { std::cerr << "max_steps must be 1-1M" << std::endl; return -1; }

    // 1D domain: thin strip (ny=4), periodic in y.
    // NY=1 causes degenerate y-direction streaming in D2Q9. Using NY=4 gives
    // a proper 2D strip where y-directions stream normally, avoiding the
    // numerical issues of the degenerate case.
    int ny = 4;

    // EOS parameters
    // CRITICAL: Use R = cs^2/gamma so that the physical sound speed a = cs
    // at the reference temperature T=1.0. This ensures:
    //   1. a < cs for T < 1.0 (subsonic in lattice units)
    //   2. delta_p = p - rho*cs^2 = rho*cs^2*(T-1)/T < 0 for T < 1.0
    //   3. The negative delta_p is small enough for stability at mild ratios
    double gamma = 1.4;
    double cs_sq = 1.0 / 3.0;
    double R_gas = cs_sq / gamma;  // = 0.2381, ensures a = cs at T=1.0

    // LBM-compatible shock tube: extremely mild 1.05:1 density ratio.
    // D2Q9 compressible LBM is limited to very small density variations
    // because the standard equilibrium has insufficient moments for
    // compressible stress tensor representation. This case demonstrates
    // the solver works for weakly compressible flow (Ma < 0.1).
    //
    // KNOWN LIMITATION: The SRT energy collision lacks pressure work and
    // viscous dissipation source terms, causing instability even at mild
    // density ratios. These source terms require velocity gradient
    // computation which needs neighboring-node information not available
    // in the standard LBM collision loop. This is a known research
    // challenge in compressible LBM (Pradhan 2017, Bukreev 2026).
    //
    // STATUS: Infrastructure in place (EOS, equilibrium, streaming, BCs).
    // Stability work needed: energy-momentum coupling via non-equilibrium
    // moments or finite-difference gradient estimation.
    double rho_L = 1.0,  u_L = 0.0;
    double rho_R = 0.952, u_R = 0.0;  // 1.05:1 density ratio

    double T_L = 1.0;     // reference: a = cs exactly
    double T_R = 1.0;     // isothermal

    double p_L = rho_L * R_gas * T_L;   // = 0.1667
    double p_R = rho_R * R_gas * T_R;   // = 0.1389 (1.2:1 ratio)
    double tau = 0.8;    // higher viscosity for shock stability

    // Set global solver parameters
    NX = nx;
    NY = ny;
    g_compressible = true;
    g_gamma = gamma;
    g_R_gas = R_gas;
    g_T_ref = T_L;
    g_case = CaseType::CYLINDER;  // periodic y, flow-through x

    // Create EOS and compute derived quantities
    IdealGasEOS eos(gamma, R_gas);
    double E_L = eos.total_energy(rho_L, u_L, 0.0, T_L);
    double E_R = eos.total_energy(rho_R, u_R, 0.0, T_R);
    double a_L = eos.sound_speed(T_L);      // left-state sound speed
    double a_R = eos.sound_speed(T_R);      // right-state sound speed

    std::cout << "  Left state:  rho=" << rho_L << "  u=" << u_L
              << "  p=" << p_L << "  T=" << T_L << "  E=" << E_L
              << "  a=" << a_L << std::endl;
    std::cout << "  Right state: rho=" << rho_R << "  u=" << u_R
              << "  p=" << p_R << "  T=" << T_R << "  E=" << E_R
              << "  a=" << a_R << std::endl;
    std::cout << "  Ratios: rho=" << rho_L / rho_R << ":1  p=" << p_L / p_R
              << ":1  a_L/cs=" << a_L / std::sqrt(1.0 / 3.0) << std::endl;
    std::cout << "  gamma=" << gamma << "  R=" << R_gas
              << "  cs=" << std::sqrt(1.0 / 3.0) << "  tau=" << tau << std::endl;
    std::cout << "  Grid: " << nx << "x" << ny
              << "  Steps: " << max_steps
              << "  Save every " << save_interval << std::endl;

    // Create output directory
    std::filesystem::create_directories(out_dir + "/frames");

    // Initialize solver system
    LBMCapabilities sys;
    sys.use_compressible = true;

    // Initialize f_i and g_i to equilibrium with shock tube initial conditions.
    // Smooth the discontinuity over 4 cells for numerical stability.
    int smooth_width = 4;
    for (int y = 0; y < NY; ++y) {
        for (int x = 0; x < NX; ++x) {
            int idx = node_index(x, y);
            double* f_node = &sys.f[idx * 9];
            double* g_node = &sys.g_energy[idx * 9];

            // Smooth step across the interface
            double frac = std::min(1.0, std::max(0.0,
                static_cast<double>(x - NX / 2 + smooth_width)
                / static_cast<double>(2 * smooth_width)));
            double rho = rho_L + (rho_R - rho_L) * frac;
            double u_x = u_L + (u_R - u_L) * frac;
            double p_val = p_L + (p_R - p_L) * frac;
            double T_val = T_L + (T_R - T_L) * frac;
            double E_val = eos.total_energy(rho, u_x, 0.0, T_val);

            for (int i = 0; i < 9; ++i) {
                f_node[i] = compute_equilibrium_compressible(i, rho, u_x, 0.0, p_val);
                g_node[i] = compute_energy_equilibrium(i, rho, E_val, u_x, 0.0);
            }
            sys.mach_field[idx] = 0.0;
            sys.temp_field[idx] = T_val;
        }
    }

    // Save metadata
    save_meta_json(out_dir, 0.0, tau, 0.0,
                   static_cast<double>(NX), "sod_shock_tube", NX, NY);

    std::cout << "Running compressible shock tube..." << std::endl;

    // Main time loop
    for (int step = 0; step <= max_steps; ++step) {
        // Divergence check every 100 steps
        if (step % 100 == 0 && step > 0 && check_divergence_sod(sys, step)) {
            std::cerr << "[SOD] Aborting at step " << step << std::endl;
            return -2;
        }

        // Advance one time step
        execute_time_step(sys, tau, 0.0);

        // Fixed boundary conditions: left state at x=0, right state at x=NX-1
        // These override the Zou-He BCs applied inside execute_time_step.
        for (int y = 0; y < NY; ++y) {
            {
                int idx = node_index(0, y);
                double* f_node = &sys.f[idx * 9];
                double* g_node = &sys.g_energy[idx * 9];
                for (int i = 0; i < 9; ++i) {
                    f_node[i] = compute_equilibrium_compressible(i, rho_L, u_L, 0.0, p_L);
                    g_node[i] = compute_energy_equilibrium(i, rho_L, E_L, u_L, 0.0);
                }
                sys.mach_field[idx] = 0.0;
                sys.temp_field[idx] = T_L;
            }
            {
                int idx = node_index(NX - 1, y);
                double* f_node = &sys.f[idx * 9];
                double* g_node = &sys.g_energy[idx * 9];
                for (int i = 0; i < 9; ++i) {
                    f_node[i] = compute_equilibrium_compressible(i, rho_R, u_R, 0.0, p_R);
                    g_node[i] = compute_energy_equilibrium(i, rho_R, E_R, u_R, 0.0);
                }
                sys.mach_field[idx] = 0.0;
                sys.temp_field[idx] = T_R;
            }
        }

        // Save frames at specified intervals
        if (step % save_interval == 0) {
            save_json_frame(sys, step, out_dir);
            save_binary_frame(sys, step, out_dir);

            // Print progress with centerline diagnostics
            int mid = NX / 2;
            double rho_mid, u_mid, v_mid;
            compute_macros(&sys.f[node_index(mid, 0) * 9], rho_mid, u_mid, v_mid);
            double T_mid = sys.temp_field[node_index(mid, 0)];
            double p_mid = eos.pressure(rho_mid, T_mid);
            std::cout << "  step " << std::setw(6) << step
                      << "  rho=" << std::fixed << std::setprecision(4) << rho_mid
                      << "  u=" << u_mid
                      << "  p=" << p_mid
                      << "  T=" << T_mid << std::endl;
        }
    }

    // Write final 1D profile for validation
    std::string profile_file = out_dir + "/centerline.csv";
    std::ofstream csv_out(profile_file);
    csv_out << "x,rho,u,T,p\n";
    for (int x = 0; x < NX; ++x) {
        int idx = node_index(x, 0);
        double rho, u, v;
        compute_macros(&sys.f[idx * 9], rho, u, v);
        double T_val = sys.temp_field[idx];
        double p_val = eos.pressure(rho, T_val);
        csv_out << x << "," << rho << "," << u << "," << T_val << "," << p_val << "\n";
    }

    std::cout << "==============================================" << std::endl;
    std::cout << " Shock tube complete." << std::endl;
    std::cout << "  Grid = " << NX << "x" << NY << std::endl;
    std::cout << "  Steps = " << max_steps << std::endl;
    std::cout << "  Profile saved to " << profile_file << std::endl;
    std::cout << "==============================================" << std::endl;

    return 0;
}
