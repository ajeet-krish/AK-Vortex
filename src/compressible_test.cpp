#include <gtest/gtest.h>
#include "eos.hpp"
#include "compressible.hpp"
#include "lbm_types.hpp"
#include <cmath>

// ==========================================================================
// Unit tests for Compressible LBM (HDDF) components
// ==========================================================================

// ------------------------------------------------------------------
// IdealGasEOS tests (use R=1.0 explicitly to test the struct)
// ------------------------------------------------------------------
TEST(CompressibleEOS, PressureFromDensityTemperature) {
    IdealGasEOS eos(1.4, 1.0);
    double rho = 1.2;
    double T = 1.5;
    double p = eos.pressure(rho, T);
    EXPECT_NEAR(p, rho * 1.0 * T, 1e-12);
}

TEST(CompressibleEOS, TemperatureFromEnergy) {
    IdealGasEOS eos(1.4, 1.0);
    double rho = 1.0;
    double u = 0.1, v = 0.2;
    double u2 = u * u + v * v;
    double T_true = 1.5;
    double E = eos.total_energy(rho, u, v, T_true);
    double T_calc = eos.temperature(rho, E, u2);
    EXPECT_NEAR(T_calc, T_true, 1e-12);
}

TEST(CompressibleEOS, SoundSpeed) {
    IdealGasEOS eos(1.4, 1.0);
    double T = 1.0;
    double a = eos.sound_speed(T);
    // a = sqrt(gamma * R * T) = sqrt(1.4 * 1.0 * 1.0) = sqrt(1.4)
    EXPECT_NEAR(a, std::sqrt(1.4), 1e-12);
}

TEST(CompressibleEOS, MachNumber) {
    IdealGasEOS eos(1.4, 1.0);
    double T = 1.0;
    double a = eos.sound_speed(T);
    double u = 0.5 * a;  // Ma = 0.5
    double v = 0.0;
    double ma = eos.mach_number(u, v, T);
    EXPECT_NEAR(ma, 0.5, 1e-12);
}

TEST(CompressibleEOS, DerivedQuantities) {
    IdealGasEOS eos(1.4, 1.0);
    // cv = R / (gamma - 1) = 1.0 / 0.4 = 2.5
    EXPECT_NEAR(eos.cv, 2.5, 1e-12);
    // cp = gamma * cv = 1.4 * 2.5 = 3.5
    EXPECT_NEAR(eos.cp, 3.5, 1e-12);
    // cp - cv = R = 1.0
    EXPECT_NEAR(eos.cp - eos.cv, eos.R, 1e-12);
}

// ------------------------------------------------------------------
// Compressible equilibrium tests (use default R=cs^2=1/3 for lattice consistency)
// ------------------------------------------------------------------
TEST(CompressibleEquilibrium, MomentsConservation) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);  // R = cs^2 for D2Q9 consistency
    double rho = 1.2;
    double u = 0.1, v = 0.05;
    double T = 1.3;
    double p = eos.pressure(rho, T);

    double sum_f = 0.0;
    double mx = 0.0, my = 0.0;
    for (int i = 0; i < 9; ++i) {
        double feq = compute_equilibrium_compressible(i, rho, u, v, p);
        sum_f += feq;
        mx += feq * cx[i];
        my += feq * cy[i];
    }
    EXPECT_NEAR(sum_f, rho, 1e-10);
    EXPECT_NEAR(mx, rho * u, 1e-10);
    EXPECT_NEAR(my, rho * v, 1e-10);
}

TEST(CompressibleEquilibrium, RestState) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);  // R = cs^2 = 1/3
    double rho = 1.0;
    double u = 0.0, v = 0.0;
    // At T=1: p = rho*R*T = 1*(1/3)*1 = 1/3 = rho*cs^2, so delta_p = 0
    double p = eos.pressure(rho, 1.0);

    for (int i = 0; i < 9; ++i) {
        double feq = compute_equilibrium_compressible(i, rho, u, v, p);
        // With delta_p = 0, f_i^eq = w_i * rho (standard incompressible form)
        EXPECT_NEAR(feq, weights[i] * rho, 1e-12);
    }
}

TEST(CompressibleEquilibrium, NonZeroMach) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double rho = 1.0;
    double u = 0.05, v = 0.0;
    double T = 1.0;
    double p = eos.pressure(rho, T);

    double sum_f = 0.0;
    for (int i = 0; i < 9; ++i) {
        sum_f += compute_equilibrium_compressible(i, rho, u, v, p);
    }
    // Mass must be preserved regardless of velocity
    EXPECT_NEAR(sum_f, rho, 1e-10);
}

// ------------------------------------------------------------------
// Energy equilibrium tests
// ------------------------------------------------------------------
TEST(CompressibleEnergy, EquilibriumMoments) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double rho = 1.0;
    double u = 0.1, v = 0.0;
    double T = 1.2;
    double p = eos.pressure(rho, T);
    double E = eos.total_energy(rho, u, v, T);

    double sum_g = 0.0;
    double mx = 0.0, my = 0.0;
    for (int i = 0; i < 9; ++i) {
        double g_eq = compute_energy_equilibrium(i, rho, E, u, v);
        sum_g += g_eq;
        mx += g_eq * cx[i];
        my += g_eq * cy[i];
    }
    EXPECT_NEAR(sum_g, E, 1e-10);
    // Energy momentum: sum(g_i^eq * e_i) = E*u
    EXPECT_NEAR(mx, E * u, 1e-10);
    EXPECT_NEAR(my, E * v, 1e-10);
}

TEST(CompressibleEnergy, RestState) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double rho = 1.0;
    double u = 0.0, v = 0.0;
    double T = 1.0;
    double p = eos.pressure(rho, T);
    double E = eos.total_energy(rho, u, v, T);

    for (int i = 0; i < 9; ++i) {
        double g_eq = compute_energy_equilibrium(i, rho, E, u, v);
        EXPECT_NEAR(g_eq, weights[i] * E, 1e-12);
    }
}

// ------------------------------------------------------------------
// Compressible macros tests
// ------------------------------------------------------------------
TEST(CompressibleMacros, RecoverFromEquilibrium) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double rho_in = 1.3;
    double u_in = 0.08, v_in = -0.03;
    double T_in = 1.1;
    double p_in = eos.pressure(rho_in, T_in);
    double E_in = eos.total_energy(rho_in, u_in, v_in, T_in);

    double f_node[9], g_node[9];
    for (int i = 0; i < 9; ++i) {
        f_node[i] = compute_equilibrium_compressible(i, rho_in, u_in, v_in, p_in);
        g_node[i] = compute_energy_equilibrium(i, rho_in, E_in, u_in, v_in);
    }

    double rho, u, v, T, E, p;
    compute_macros_compressible(f_node, g_node, eos, rho, u, v, T, E, p);

    EXPECT_NEAR(rho, rho_in, 1e-10);
    EXPECT_NEAR(u, u_in, 1e-10);
    EXPECT_NEAR(v, v_in, 1e-10);
    EXPECT_NEAR(T, T_in, 1e-10);
    EXPECT_NEAR(E, E_in, 1e-10);
    EXPECT_NEAR(p, p_in, 1e-10);
}

TEST(CompressibleMacros, RestRecovery) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double rho_in = 1.0;
    double T_in = 1.0;
    double p_in = eos.pressure(rho_in, T_in);
    double E_in = eos.total_energy(rho_in, 0.0, 0.0, T_in);

    double f_node[9], g_node[9];
    for (int i = 0; i < 9; ++i) {
        f_node[i] = compute_equilibrium_compressible(i, rho_in, 0.0, 0.0, p_in);
        g_node[i] = compute_energy_equilibrium(i, rho_in, E_in, 0.0, 0.0);
    }

    double rho, u, v, T, E, p;
    compute_macros_compressible(f_node, g_node, eos, rho, u, v, T, E, p);

    EXPECT_NEAR(rho, 1.0, 1e-12);
    EXPECT_NEAR(u, 0.0, 1e-12);
    EXPECT_NEAR(v, 0.0, 1e-12);
    EXPECT_NEAR(T, 1.0, 1e-12);
}

// ------------------------------------------------------------------
// Positivity limiter tests
// ------------------------------------------------------------------
TEST(CompressiblePositivity, NegativeDensityClamp) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double f_node[9] = {0};
    double g_node[9] = {0};

    // Create a distribution with very small (near-zero) density
    double tiny = 1e-6;
    for (int i = 0; i < 9; ++i) {
        f_node[i] = tiny * weights[i];
        g_node[i] = weights[i];  // will need adjustment
    }

    double rho, u, v, T, E, p;
    compute_macros_compressible(f_node, g_node, eos, rho, u, v, T, E, p);
    EXPECT_LT(rho, 0.01);

    apply_positivity_limiter(f_node, g_node, eos, rho, u, v, T, E, p);

    // After limiter, density should be clamped to 0.01
    EXPECT_GE(rho, 0.01 - 1e-10);
    EXPECT_TRUE(std::isfinite(rho));
    EXPECT_TRUE(std::isfinite(T));
    EXPECT_TRUE(T > 0.0);
}

TEST(CompressiblePositivity, NegativeTemperatureClamp) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double f_node[9], g_node[9];

    // Normal density but energy too low for positive temperature
    double rho = 1.0;
    for (int i = 0; i < 9; ++i) {
        f_node[i] = weights[i] * rho;
        g_node[i] = -1.0;  // negative energy -> negative temperature
    }

    double rho_out, u, v, T, E, p;
    compute_macros_compressible(f_node, g_node, eos, rho_out, u, v, T, E, p);
    EXPECT_LT(T, 0.0);

    apply_positivity_limiter(f_node, g_node, eos, rho_out, u, v, T, E, p);

    // After limiter, temperature should be clamped to 0.01
    EXPECT_GE(T, 0.01 - 1e-10);
    EXPECT_TRUE(std::isfinite(T));
    EXPECT_TRUE(T > 0.0);
}

// ------------------------------------------------------------------
// MRT collision produces valid distribution
// ------------------------------------------------------------------
TEST(CompressibleCollision, MRTCollisionValid) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double rho = 1.0;
    double u = 0.05, v = 0.0;
    double T = 1.0;
    double p = eos.pressure(rho, T);
    double E = eos.total_energy(rho, u, v, T);

    double f_node[9], g_node[9];
    for (int i = 0; i < 9; ++i) {
        f_node[i] = compute_equilibrium_compressible(i, rho, u, v, p);
        g_node[i] = compute_energy_equilibrium(i, rho, E, u, v);
    }

    MRTParams mrt = MRTParams::from_tau(0.8);
    double tau_g = 0.5 + 0.71 * (0.8 - 0.5);

    compressible_mrt_collide(f_node, g_node, rho, u, v, T, E, p,
                             mrt, 0.8, tau_g, eos);

    // After collision, moments should be preserved
    double rho2, u2, v2, T2, E2, p2;
    compute_macros_compressible(f_node, g_node, eos, rho2, u2, v2, T2, E2, p2);

    // MRT preserves conserved moments (rho, jx, jy)
    EXPECT_NEAR(rho2, rho, 1e-10);
    EXPECT_NEAR(u2, u, 1e-10);
    EXPECT_NEAR(v2, v, 1e-10);
    // SRT preserves energy moment
    EXPECT_NEAR(E2, E, 1e-10);
}

TEST(CompressibleCollision, NonEquilibriumCollision) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double rho = 1.0;
    double u = 0.05, v = 0.0;
    double T = 1.0;
    double p = eos.pressure(rho, T);
    double E = eos.total_energy(rho, u, v, T);

    // Start from a perturbed (non-equilibrium) state
    double f_node[9], g_node[9];
    for (int i = 0; i < 9; ++i) {
        f_node[i] = compute_equilibrium_compressible(i, rho, u, v, p) * (1.0 + 0.01 * (i - 4));
        g_node[i] = compute_energy_equilibrium(i, rho, E, u, v) * (1.0 + 0.01 * (i - 4));
    }

    // Compute initial E from perturbed g_i
    double E_initial = 0.0;
    for (int i = 0; i < 9; ++i) E_initial += g_node[i];

    MRTParams mrt = MRTParams::from_tau(0.8);
    double tau_g = 0.5 + 0.71 * (0.8 - 0.5);

    compressible_mrt_collide(f_node, g_node, rho, u, v, T, E, p,
                             mrt, 0.8, tau_g, eos);

    // Conserved moments should still be preserved
    double rho2, u2, v2, T2, E2, p2;
    compute_macros_compressible(f_node, g_node, eos, rho2, u2, v2, T2, E2, p2);
    EXPECT_NEAR(rho2, rho, 1e-10);

    // Energy relaxes toward E_eq (SRT collision is dissipative for non-equilibrium)
    // E should move closer to the equilibrium E value
    double E_eq_target = E;  // E_eq = E since g_i^eq is based on E
    double dist_before = std::abs(E_initial - E_eq_target);
    double dist_after = std::abs(E2 - E_eq_target);
    EXPECT_LT(dist_after, dist_before + 1e-10);  // energy should relax toward equilibrium

    // All values should remain finite
    for (int i = 0; i < 9; ++i) {
        EXPECT_TRUE(std::isfinite(f_node[i]));
        EXPECT_TRUE(std::isfinite(g_node[i]));
    }
}

// ------------------------------------------------------------------
// Initialize compressible fields
// ------------------------------------------------------------------
TEST(CompressibleInit, EquilibriumConsistent) {
    NX = 10;
    NY = 10;
    LBMCapabilities sys;
    sys.use_compressible = true;

    IdealGasEOS eos(1.4, 1.0 / 3.0);  // R = cs^2 for D2Q9 consistency
    double T_ref = 1.0;
    initialize_compressible(sys, eos, T_ref);

    for (int y = 0; y < NY; ++y) {
        for (int x = 0; x < NX; ++x) {
            int idx = node_index(x, y);
            if (sys.obstacle[idx]) continue;
            double rho, u, v, T, E, p;
            compute_macros_compressible(&sys.f[idx * 9], &sys.g_energy[idx * 9],
                                        eos, rho, u, v, T, E, p);
            EXPECT_NEAR(rho, 1.0, 1e-10);
            EXPECT_NEAR(u, 0.0, 1e-10);
            EXPECT_NEAR(v, 0.0, 1e-10);
            EXPECT_NEAR(T, T_ref, 1e-10);
        }
    }
}

// Reset NX/NY to defaults for other test suites
TEST(CompressibleInit, ResetDefaults) {
    NX = 1200;
    NY = 600;
}

// ==========================================================================
// Integration tests for compressible flow extension (Phase 9)
// ==========================================================================

// ------------------------------------------------------------------
// 1a. Equilibrium moment conservation -- parametric (multiple states)
// ------------------------------------------------------------------
TEST(CompressibleEquilibriumParametric, LowDensityHighVelocity) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double rho = 0.5;
    double u = 0.15, v = -0.08;
    double T = 0.8;
    double p = eos.pressure(rho, T);

    double sum_f = 0.0, mx = 0.0, my = 0.0;
    for (int i = 0; i < 9; ++i) {
        double feq = compute_equilibrium_compressible(i, rho, u, v, p);
        sum_f += feq;
        mx += feq * cx[i];
        my += feq * cy[i];
    }
    EXPECT_NEAR(sum_f, rho, 1e-10);
    EXPECT_NEAR(mx, rho * u, 1e-10);
    EXPECT_NEAR(my, rho * v, 1e-10);
}

TEST(CompressibleEquilibriumParametric, HighDensityLowTemp) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double rho = 2.0;
    double u = 0.02, v = 0.03;
    double T = 0.5;
    double p = eos.pressure(rho, T);

    double sum_f = 0.0, mx = 0.0, my = 0.0;
    for (int i = 0; i < 9; ++i) {
        double feq = compute_equilibrium_compressible(i, rho, u, v, p);
        sum_f += feq;
        mx += feq * cx[i];
        my += feq * cy[i];
    }
    EXPECT_NEAR(sum_f, rho, 1e-10);
    EXPECT_NEAR(mx, rho * u, 1e-10);
    EXPECT_NEAR(my, rho * v, 1e-10);
}

TEST(CompressibleEquilibriumParametric, HighTempPressure) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double rho = 1.5;
    double u = 0.10, v = 0.05;
    double T = 2.0;
    double p = eos.pressure(rho, T);

    double sum_f = 0.0, mx = 0.0, my = 0.0;
    for (int i = 0; i < 9; ++i) {
        double feq = compute_equilibrium_compressible(i, rho, u, v, p);
        sum_f += feq;
        mx += feq * cx[i];
        my += feq * cy[i];
    }
    EXPECT_NEAR(sum_f, rho, 1e-10);
    EXPECT_NEAR(mx, rho * u, 1e-10);
    EXPECT_NEAR(my, rho * v, 1e-10);
}

TEST(CompressibleEquilibriumParametric, DiagonalVelocity) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double rho = 1.0;
    double u = 0.08, v = 0.06;
    double T = 1.0;
    double p = eos.pressure(rho, T);

    double sum_f = 0.0, mx = 0.0, my = 0.0;
    for (int i = 0; i < 9; ++i) {
        double feq = compute_equilibrium_compressible(i, rho, u, v, p);
        sum_f += feq;
        mx += feq * cx[i];
        my += feq * cy[i];
    }
    EXPECT_NEAR(sum_f, rho, 1e-10);
    EXPECT_NEAR(mx, rho * u, 1e-10);
    EXPECT_NEAR(my, rho * v, 1e-10);
}

// ------------------------------------------------------------------
// 1b. Compressible pressure tensor consistency
//    The EOS correction ensures: sum(f_i^eq * e_ia * e_ib) = rho*u_a*u_b + p*delta_ab
//    This is the KEY difference from incompressible equilibrium.
// ------------------------------------------------------------------
TEST(CompressiblePressureTensor, NormalStressXX) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double rho = 1.0;
    double u = 0.0, v = 0.0;
    double T = 1.2;
    double p = eos.pressure(rho, T);

    // sum(f_i^eq * cx_i^2) should equal rho*u*u + p = p (since u=0)
    double sum_xx = 0.0;
    for (int i = 0; i < 9; ++i) {
        double feq = compute_equilibrium_compressible(i, rho, u, v, p);
        sum_xx += feq * cx[i] * cx[i];
    }
    EXPECT_NEAR(sum_xx, rho * u * u + p, 1e-10);
}

TEST(CompressiblePressureTensor, NormalStressYY) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double rho = 1.0;
    double u = 0.0, v = 0.0;
    double T = 1.2;
    double p = eos.pressure(rho, T);

    // sum(f_i^eq * cy_i^2) should equal rho*v*v + p = p (since v=0)
    double sum_yy = 0.0;
    for (int i = 0; i < 9; ++i) {
        double feq = compute_equilibrium_compressible(i, rho, u, v, p);
        sum_yy += feq * cy[i] * cy[i];
    }
    EXPECT_NEAR(sum_yy, rho * v * v + p, 1e-10);
}

TEST(CompressiblePressureTensor, ShearStressXY) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double rho = 1.0;
    double u = 0.05, v = 0.03;
    double T = 1.0;
    double p = eos.pressure(rho, T);

    // sum(f_i^eq * cx_i * cy_i) should equal rho*u*v
    double sum_xy = 0.0;
    for (int i = 0; i < 9; ++i) {
        double feq = compute_equilibrium_compressible(i, rho, u, v, p);
        sum_xy += feq * cx[i] * cy[i];
    }
    EXPECT_NEAR(sum_xy, rho * u * v, 1e-10);
}

// ------------------------------------------------------------------
// 2. Energy equilibrium moment conservation (parametric)
// ------------------------------------------------------------------
TEST(CompressibleEnergyParametric, HighEnergyState) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double rho = 1.5;
    double u = 0.12, v = 0.04;
    double T = 2.0;
    double p = eos.pressure(rho, T);
    double E = eos.total_energy(rho, u, v, T);

    double sum_g = 0.0, mx = 0.0, my = 0.0;
    for (int i = 0; i < 9; ++i) {
        double g_eq = compute_energy_equilibrium(i, rho, E, u, v);
        sum_g += g_eq;
        mx += g_eq * cx[i];
        my += g_eq * cy[i];
    }
    EXPECT_NEAR(sum_g, E, 1e-10);
    EXPECT_NEAR(mx, E * u, 1e-10);
    EXPECT_NEAR(my, E * v, 1e-10);
}

TEST(CompressibleEnergyParametric, ColdHighDensity) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double rho = 2.5;
    double u = 0.01, v = -0.02;
    double T = 0.5;
    double p = eos.pressure(rho, T);
    double E = eos.total_energy(rho, u, v, T);

    double sum_g = 0.0, mx = 0.0, my = 0.0;
    for (int i = 0; i < 9; ++i) {
        double g_eq = compute_energy_equilibrium(i, rho, E, u, v);
        sum_g += g_eq;
        mx += g_eq * cx[i];
        my += g_eq * cy[i];
    }
    EXPECT_NEAR(sum_g, E, 1e-10);
    EXPECT_NEAR(mx, E * u, 1e-10);
    EXPECT_NEAR(my, E * v, 1e-10);
}

// ------------------------------------------------------------------
// 3. EOS consistency (parametric combinations)
// ------------------------------------------------------------------
TEST(CompressibleEOSConsistency, PressureTemperatureRelation) {
    // p = rho * R * T for various states
    double gammas[] = {1.4, 1.67};
    double Rs[] = {1.0 / 3.0, 0.5};
    for (double gamma : gammas) {
        for (double R : Rs) {
            IdealGasEOS eos(gamma, R);
            for (double rho : {0.5, 1.0, 1.5, 2.0}) {
                for (double T : {0.8, 1.0, 1.2, 1.5}) {
                    double p = eos.pressure(rho, T);
                    EXPECT_NEAR(p, rho * R * T, 1e-12)
                        << "Failed for rho=" << rho << " T=" << T;
                }
            }
        }
    }
}

TEST(CompressibleEOSConsistency, SoundSpeedFromGammaRT) {
    // a = sqrt(gamma * R * T) for various states
    double gammas[] = {1.4, 1.67};
    double Rs[] = {1.0 / 3.0, 0.5};
    for (double gamma : gammas) {
        for (double R : Rs) {
            IdealGasEOS eos(gamma, R);
            for (double T : {0.5, 1.0, 2.0}) {
                double a = eos.sound_speed(T);
                double a_expected = std::sqrt(gamma * R * T);
                EXPECT_NEAR(a, a_expected, 1e-12)
                    << "Failed for T=" << T;
            }
        }
    }
}

TEST(CompressibleEOSConsistency, MachNumberFromVelocityAndSoundSpeed) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double T = 1.0;
    double a = eos.sound_speed(T);

    for (double speed : {0.1, 0.3, 0.5, 0.8}) {
        double u = speed * a;  // |u| = speed * a
        double ma = eos.mach_number(u, 0.0, T);
        EXPECT_NEAR(ma, speed, 1e-10)
            << "Failed for speed=" << speed;
    }
}

TEST(CompressibleEOSConsistency, TotalEnergyDecomposition) {
    // E = rho * cv * T + 0.5 * rho * (u^2 + v^2)
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    for (double rho : {0.8, 1.2}) {
        for (double T : {0.8, 1.2}) {
            for (double u : {0.0, 0.05, 0.10}) {
                for (double v : {0.0, 0.03, 0.07}) {
                    double E = eos.total_energy(rho, u, v, T);
                    double E_expected = rho * eos.cv * T + 0.5 * rho * (u * u + v * v);
                    EXPECT_NEAR(E, E_expected, 1e-12)
                        << "Failed for rho=" << rho << " T=" << T
                        << " u=" << u << " v=" << v;
                }
            }
        }
    }
}

// ------------------------------------------------------------------
// 4. Positivity limiter -- moment preservation after clamping
// ------------------------------------------------------------------
TEST(CompressiblePositivityLimiter, MomentsPreservedAfterDensityClamp) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double rho_orig = 1.0;
    double u_orig = 0.05;
    double T_orig = 1.0;
    double p_orig = eos.pressure(rho_orig, T_orig);
    double E_orig = eos.total_energy(rho_orig, u_orig, 0.0, T_orig);

    double f_node[9], g_node[9];
    for (int i = 0; i < 9; ++i) {
        f_node[i] = compute_equilibrium_compressible(i, rho_orig, u_orig, 0.0, p_orig);
        g_node[i] = compute_energy_equilibrium(i, rho_orig, E_orig, u_orig, 0.0);
    }

    // Artificially reduce all f_i to simulate near-zero density
    for (int i = 0; i < 9; ++i) {
        f_node[i] *= 0.005;  // rho ~ 0.005
    }

    double rho, u, v, T, E, p;
    compute_macros_compressible(f_node, g_node, eos, rho, u, v, T, E, p);
    EXPECT_LT(rho, 0.01);

    apply_positivity_limiter(f_node, g_node, eos, rho, u, v, T, E, p);

    // After clamping, density should be 0.01 and all values finite
    EXPECT_NEAR(rho, 0.01, 1e-10);
    EXPECT_TRUE(std::isfinite(T));
    EXPECT_TRUE(T > 0.0);
    EXPECT_TRUE(std::isfinite(p));
    EXPECT_TRUE(p > 0.0);

    // Recompute f_node sums to verify consistency
    double sum_f = 0.0;
    for (int i = 0; i < 9; ++i) sum_f += f_node[i];
    EXPECT_NEAR(sum_f, 0.01, 1e-10);

    // Energy sum should also be consistent
    double sum_g = 0.0;
    for (int i = 0; i < 9; ++i) sum_g += g_node[i];
    EXPECT_TRUE(std::isfinite(sum_g));
}

TEST(CompressiblePositivityLimiter, BothClampsActivate) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double f_node[9] = {0};
    double g_node[9] = {0};

    // Near-zero density AND negative energy (both clamps needed)
    for (int i = 0; i < 9; ++i) {
        f_node[i] = 1e-6 * weights[i];  // rho ~ 1e-6
        g_node[i] = -0.5 * weights[i];   // negative energy
    }

    double rho, u, v, T, E, p;
    compute_macros_compressible(f_node, g_node, eos, rho, u, v, T, E, p);

    apply_positivity_limiter(f_node, g_node, eos, rho, u, v, T, E, p);

    EXPECT_GE(rho, 0.01 - 1e-10);
    EXPECT_GE(T, 0.01 - 1e-10);
    EXPECT_TRUE(std::isfinite(rho));
    EXPECT_TRUE(std::isfinite(T));
    EXPECT_TRUE(std::isfinite(p));
}

// ------------------------------------------------------------------
// 5. Compressible macros recovery (parametric states)
// ------------------------------------------------------------------
TEST(CompressibleMacrosParametric, RecoverNontrivialState) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double rho_in = 1.5;
    double u_in = 0.12, v_in = -0.06;
    double T_in = 1.8;
    double p_in = eos.pressure(rho_in, T_in);
    double E_in = eos.total_energy(rho_in, u_in, v_in, T_in);

    double f_node[9], g_node[9];
    for (int i = 0; i < 9; ++i) {
        f_node[i] = compute_equilibrium_compressible(i, rho_in, u_in, v_in, p_in);
        g_node[i] = compute_energy_equilibrium(i, rho_in, E_in, u_in, v_in);
    }

    double rho, u, v, T, E, p;
    compute_macros_compressible(f_node, g_node, eos, rho, u, v, T, E, p);

    EXPECT_NEAR(rho, rho_in, 1e-10);
    EXPECT_NEAR(u, u_in, 1e-10);
    EXPECT_NEAR(v, v_in, 1e-10);
    EXPECT_NEAR(T, T_in, 1e-10);
    EXPECT_NEAR(E, E_in, 1e-10);
    EXPECT_NEAR(p, p_in, 1e-10);
}

TEST(CompressibleMacrosParametric, RecoverWithHighTemperature) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double rho_in = 1.0;
    double u_in = 0.05, v_in = 0.03;
    double T_in = 3.0;
    double p_in = eos.pressure(rho_in, T_in);
    double E_in = eos.total_energy(rho_in, u_in, v_in, T_in);

    double f_node[9], g_node[9];
    for (int i = 0; i < 9; ++i) {
        f_node[i] = compute_equilibrium_compressible(i, rho_in, u_in, v_in, p_in);
        g_node[i] = compute_energy_equilibrium(i, rho_in, E_in, u_in, v_in);
    }

    double rho, u, v, T, E, p;
    compute_macros_compressible(f_node, g_node, eos, rho, u, v, T, E, p);

    EXPECT_NEAR(rho, rho_in, 1e-10);
    EXPECT_NEAR(u, u_in, 1e-10);
    EXPECT_NEAR(v, v_in, 1e-10);
    EXPECT_NEAR(T, T_in, 1e-10);
}

// ------------------------------------------------------------------
// 6. MRT collision -- conserved quantities preserved across tau values
// ------------------------------------------------------------------
TEST(CompressibleCollisionParametric, ConservationAcrossTauValues) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);

    double taus[] = {0.55, 0.8, 1.0, 1.5, 2.0};
    for (double tau_f : taus) {
        double tau_g = 0.5 + 0.71 * (tau_f - 0.5);
        double rho = 1.0;
        double u = 0.08, v = -0.04;
        double T = 1.2;
        double p = eos.pressure(rho, T);
        double E = eos.total_energy(rho, u, v, T);

        double f_node[9], g_node[9];
        for (int i = 0; i < 9; ++i) {
            f_node[i] = compute_equilibrium_compressible(i, rho, u, v, p);
            g_node[i] = compute_energy_equilibrium(i, rho, E, u, v);
        }

        MRTParams mrt = MRTParams::from_tau(tau_f);
        compressible_mrt_collide(f_node, g_node, rho, u, v, T, E, p,
                                 mrt, tau_f, tau_g, eos);

        double rho2, u2, v2, T2, E2, p2;
        compute_macros_compressible(f_node, g_node, eos, rho2, u2, v2, T2, E2, p2);

        EXPECT_NEAR(rho2, rho, 1e-10) << "Mass not conserved at tau=" << tau_f;
        EXPECT_NEAR(u2, u, 1e-10) << "Momentum x not conserved at tau=" << tau_f;
        EXPECT_NEAR(v2, v, 1e-10) << "Momentum y not conserved at tau=" << tau_f;
        EXPECT_NEAR(E2, E, 1e-10) << "Energy not conserved at tau=" << tau_f;
    }
}

// ------------------------------------------------------------------
// 7. Boundary condition functions
// ------------------------------------------------------------------
TEST(CompressibleBCInflow, SetsEquilibriumAtInlet) {
    NX = 20;
    NY = 10;
    LBMCapabilities sys;
    sys.use_compressible = true;

    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double u_inflow = 0.05;
    double T_inflow = 1.2;

    compressible_bc_inflow(sys, u_inflow, T_inflow, eos);

    // Check that x=0 nodes have correct equilibrium values
    double rho_in = 1.0;

    for (int y = 0; y < NY; ++y) {
        int idx = node_index(0, y);
        double rho, u, v, T, E, p;
        compute_macros_compressible(&sys.f[idx * 9], &sys.g_energy[idx * 9],
                                    eos, rho, u, v, T, E, p);
        EXPECT_NEAR(rho, rho_in, 1e-10) << "rho wrong at y=" << y;
        EXPECT_NEAR(u, u_inflow, 1e-10) << "u wrong at y=" << y;
        EXPECT_NEAR(v, 0.0, 1e-10) << "v wrong at y=" << y;
        EXPECT_NEAR(T, T_inflow, 1e-10) << "T wrong at y=" << y;
    }
    NX = 1200;
    NY = 600;
}

TEST(CompressibleBCOutflow, ExtrapolatesFromInterior) {
    NX = 20;
    NY = 10;
    LBMCapabilities sys;
    sys.use_compressible = true;

    IdealGasEOS eos(1.4, 1.0 / 3.0);

    // Set interior nodes x=NX-2 to known values
    double rho_int = 1.1;
    double u_int = 0.04;
    double v_int = -0.01;
    double T_int = 1.05;
    double p_int = eos.pressure(rho_int, T_int);
    double E_int = eos.total_energy(rho_int, u_int, v_int, T_int);

    for (int y = 0; y < NY; ++y) {
        int idx = node_index(NX - 2, y);
        double* f_node = &sys.f[idx * 9];
        double* g_node = &sys.g_energy[idx * 9];
        for (int i = 0; i < 9; ++i) {
            f_node[i] = compute_equilibrium_compressible(i, rho_int, u_int, v_int, p_int);
            g_node[i] = compute_energy_equilibrium(i, rho_int, E_int, u_int, v_int);
        }
        sys.mach_field[idx] = eos.mach_number(u_int, v_int, T_int);
        sys.temp_field[idx] = T_int;
    }

    // Apply outflow BC
    compressible_bc_outflow(sys, eos);

    // Verify x=NX-1 matches x=NX-2
    for (int y = 0; y < NY; ++y) {
        int idx_out = node_index(NX - 1, y);
        int idx_in = node_index(NX - 2, y);
        for (int i = 0; i < 9; ++i) {
            EXPECT_NEAR(sys.f[idx_out * 9 + i], sys.f[idx_in * 9 + i], 1e-14)
                << "f mismatch at y=" << y << " i=" << i;
            EXPECT_NEAR(sys.g_energy[idx_out * 9 + i], sys.g_energy[idx_in * 9 + i], 1e-14)
                << "g mismatch at y=" << y << " i=" << i;
        }
        EXPECT_NEAR(sys.mach_field[idx_out], sys.mach_field[idx_in], 1e-14);
        EXPECT_NEAR(sys.temp_field[idx_out], sys.temp_field[idx_in], 1e-14);
    }
    NX = 1200;
    NY = 600;
}

TEST(CompressibleBCSouthInflow, SetsEquilibriumAtBottom) {
    NX = 10;
    NY = 20;
    LBMCapabilities sys;
    sys.use_compressible = true;

    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double v_inflow = 0.05;
    double T_inflow = 1.1;

    compressible_bc_south_inflow(sys, v_inflow, T_inflow, eos);

    double rho_in = 1.0;

    for (int x = 0; x < NX; ++x) {
        int idx = node_index(x, 0);
        double rho, u, v, T, E, p;
        compute_macros_compressible(&sys.f[idx * 9], &sys.g_energy[idx * 9],
                                    eos, rho, u, v, T, E, p);
        EXPECT_NEAR(rho, rho_in, 1e-10);
        EXPECT_NEAR(u, 0.0, 1e-10);
        EXPECT_NEAR(v, v_inflow, 1e-10);
        EXPECT_NEAR(T, T_inflow, 1e-10);
    }
    NX = 1200;
    NY = 600;
}

TEST(CompressibleBCNorthOutflow, ExtrapolatesFromInterior) {
    NX = 10;
    NY = 20;
    LBMCapabilities sys;
    sys.use_compressible = true;

    IdealGasEOS eos(1.4, 1.0 / 3.0);

    // Set y=NY-2 to known values
    double rho_int = 1.05;
    double u_int = 0.03;
    double v_int = 0.01;
    double T_int = 1.08;
    double p_int = eos.pressure(rho_int, T_int);
    double E_int = eos.total_energy(rho_int, u_int, v_int, T_int);

    for (int x = 0; x < NX; ++x) {
        int idx = node_index(x, NY - 2);
        double* f_node = &sys.f[idx * 9];
        double* g_node = &sys.g_energy[idx * 9];
        for (int i = 0; i < 9; ++i) {
            f_node[i] = compute_equilibrium_compressible(i, rho_int, u_int, v_int, p_int);
            g_node[i] = compute_energy_equilibrium(i, rho_int, E_int, u_int, v_int);
        }
        sys.mach_field[idx] = eos.mach_number(u_int, v_int, T_int);
        sys.temp_field[idx] = T_int;
    }

    compressible_bc_north_outflow(sys, eos);

    for (int x = 0; x < NX; ++x) {
        int idx_out = node_index(x, NY - 1);
        int idx_in = node_index(x, NY - 2);
        for (int i = 0; i < 9; ++i) {
            EXPECT_NEAR(sys.f[idx_out * 9 + i], sys.f[idx_in * 9 + i], 1e-14)
                << "f mismatch at x=" << x;
            EXPECT_NEAR(sys.g_energy[idx_out * 9 + i], sys.g_energy[idx_in * 9 + i], 1e-14)
                << "g mismatch at x=" << x;
        }
    }
    NX = 1200;
    NY = 600;
}

TEST(CompressibleBCEastOutflow, ExtrapolatesFromInterior) {
    NX = 20;
    NY = 10;
    LBMCapabilities sys;
    sys.use_compressible = true;

    IdealGasEOS eos(1.4, 1.0 / 3.0);

    // Set x=1 to known values
    double rho_int = 0.95;
    double u_int = 0.06;
    double v_int = 0.02;
    double T_int = 0.95;
    double p_int = eos.pressure(rho_int, T_int);
    double E_int = eos.total_energy(rho_int, u_int, v_int, T_int);

    for (int y = 0; y < NY; ++y) {
        int idx = node_index(1, y);
        double* f_node = &sys.f[idx * 9];
        double* g_node = &sys.g_energy[idx * 9];
        for (int i = 0; i < 9; ++i) {
            f_node[i] = compute_equilibrium_compressible(i, rho_int, u_int, v_int, p_int);
            g_node[i] = compute_energy_equilibrium(i, rho_int, E_int, u_int, v_int);
        }
        sys.mach_field[idx] = eos.mach_number(u_int, v_int, T_int);
        sys.temp_field[idx] = T_int;
    }

    compressible_bc_east_outflow(sys, eos);

    for (int y = 0; y < NY; ++y) {
        int idx_out = node_index(0, y);
        int idx_in = node_index(1, y);
        for (int i = 0; i < 9; ++i) {
            EXPECT_NEAR(sys.f[idx_out * 9 + i], sys.f[idx_in * 9 + i], 1e-14)
                << "f mismatch at y=" << y;
            EXPECT_NEAR(sys.g_energy[idx_out * 9 + i], sys.g_energy[idx_in * 9 + i], 1e-14)
                << "g mismatch at y=" << y;
        }
    }
    NX = 1200;
    NY = 600;
}

TEST(CompressibleBCWestInflow, SetsEquilibriumAtRightBoundary) {
    NX = 20;
    NY = 10;
    LBMCapabilities sys;
    sys.use_compressible = true;

    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double u_inflow = 0.04;
    double T_inflow = 1.15;

    compressible_bc_west_inflow(sys, u_inflow, T_inflow, eos);

    double rho_in = 1.0;

    for (int y = 0; y < NY; ++y) {
        int idx = node_index(NX - 1, y);
        double rho, u, v, T, E, p;
        compute_macros_compressible(&sys.f[idx * 9], &sys.g_energy[idx * 9],
                                    eos, rho, u, v, T, E, p);
        EXPECT_NEAR(rho, rho_in, 1e-10);
        EXPECT_NEAR(u, -u_inflow, 1e-10);  // West inflow enters from right
        EXPECT_NEAR(v, 0.0, 1e-10);
        EXPECT_NEAR(T, T_inflow, 1e-10);
    }
    NX = 1200;
    NY = 600;
}

// ------------------------------------------------------------------
// 8. Mach field computation
// ------------------------------------------------------------------
TEST(CompressibleMachField, ComputesCorrectly) {
    NX = 10;
    NY = 5;
    LBMCapabilities sys;
    sys.use_compressible = true;

    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double T = 1.0;
    double u = 0.05;
    double p = eos.pressure(1.0, T);
    double E = eos.total_energy(1.0, u, 0.0, T);

    // Initialize all nodes to equilibrium with known velocity
    for (int y = 0; y < NY; ++y) {
        for (int x = 0; x < NX; ++x) {
            int idx = node_index(x, y);
            for (int i = 0; i < 9; ++i) {
                sys.f[idx * 9 + i] = compute_equilibrium_compressible(i, 1.0, u, 0.0, p);
                sys.g_energy[idx * 9 + i] = compute_energy_equilibrium(i, 1.0, E, u, 0.0);
            }
            sys.mach_field[idx] = 0.0;
            sys.temp_field[idx] = T;
        }
    }

    auto mach = compute_mach_field(sys, eos);

    double expected_mach = u / eos.sound_speed(T);
    for (int y = 0; y < NY; ++y) {
        for (int x = 0; x < NX; ++x) {
            int idx = node_index(x, y);
            EXPECT_NEAR(mach[idx], expected_mach, 1e-10)
                << "Mach wrong at (" << x << "," << y << ")";
        }
    }
    NX = 1200;
    NY = 600;
}

// ------------------------------------------------------------------
// 9. Initialize with non-zero velocity
// ------------------------------------------------------------------
TEST(CompressibleInitNonzeroVelocity, EquilibriumConsistent) {
    NX = 8;
    NY = 8;
    LBMCapabilities sys;
    sys.use_compressible = true;

    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double T_ref = 1.2;
    double u_ref = 0.05;
    double v_ref = 0.03;
    initialize_compressible(sys, eos, T_ref, u_ref, v_ref);

    for (int y = 0; y < NY; ++y) {
        for (int x = 0; x < NX; ++x) {
            int idx = node_index(x, y);
            if (sys.obstacle[idx]) continue;
            double rho, u, v, T, E, p;
            compute_macros_compressible(&sys.f[idx * 9], &sys.g_energy[idx * 9],
                                        eos, rho, u, v, T, E, p);
            EXPECT_NEAR(rho, 1.0, 1e-10);
            EXPECT_NEAR(u, u_ref, 1e-10);
            EXPECT_NEAR(v, v_ref, 1e-10);
            EXPECT_NEAR(T, T_ref, 1e-10);
        }
    }
    NX = 1200;
    NY = 600;
}

// ------------------------------------------------------------------
// 10. Collision relaxation -- non-equilibrium state relaxes toward equilibrium
// ------------------------------------------------------------------
TEST(CompressibleCollisionRelaxation, MultipleCollisionsReduceNonEquilibrium) {
    IdealGasEOS eos(1.4, 1.0 / 3.0);
    double rho = 1.0;
    double u = 0.05, v = 0.0;
    double T = 1.0;
    double p = eos.pressure(rho, T);
    double E = eos.total_energy(rho, u, v, T);

    // Start from perturbed state
    double f_node[9], g_node[9];
    for (int i = 0; i < 9; ++i) {
        f_node[i] = compute_equilibrium_compressible(i, rho, u, v, p) * (1.0 + 0.1 * (i - 4));
        g_node[i] = compute_energy_equilibrium(i, rho, E, u, v) * (1.0 + 0.1 * (i - 4));
    }

    MRTParams mrt = MRTParams::from_tau(0.8);
    double tau_g = 0.5 + 0.71 * (0.8 - 0.5);

    // Compute initial non-equilibrium moment (L2 norm of f_i - f_i^eq)
    double neq_norm_before = 0.0;
    for (int i = 0; i < 9; ++i) {
        double feq = compute_equilibrium_compressible(i, rho, u, v, p);
        double diff = f_node[i] - feq;
        neq_norm_before += diff * diff;
    }
    neq_norm_before = std::sqrt(neq_norm_before);

    // Perform 5 collisions
    for (int step = 0; step < 5; ++step) {
        double rho_c, u_c, v_c, T_c, E_c, p_c;
        compute_macros_compressible(f_node, g_node, eos, rho_c, u_c, v_c, T_c, E_c, p_c);
        compressible_mrt_collide(f_node, g_node, rho_c, u_c, v_c, T_c, E_c, p_c,
                                 mrt, 0.8, tau_g, eos);
    }

    // Compute final non-equilibrium norm
    double neq_norm_after = 0.0;
    for (int i = 0; i < 9; ++i) {
        double feq = compute_equilibrium_compressible(i, rho, u, v, p);
        double diff = f_node[i] - feq;
        neq_norm_after += diff * diff;
    }
    neq_norm_after = std::sqrt(neq_norm_after);

    // Non-equilibrium should decrease
    EXPECT_LT(neq_norm_after, neq_norm_before);
    // All values should remain finite
    for (int i = 0; i < 9; ++i) {
        EXPECT_TRUE(std::isfinite(f_node[i]));
        EXPECT_TRUE(std::isfinite(g_node[i]));
    }
}
