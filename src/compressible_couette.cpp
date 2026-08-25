#include "lbm.hpp"
#include <iostream>
#include <iomanip>
#include <cmath>
#include <string>
#include <filesystem>

// ==========================================================================
// Compressible Couette Flow -- Viscous Heating + EOS Validation
// ==========================================================================
// Plane Couette flow between two parallel plates:
//   - Bottom wall (y=0): stationary, T = T_cold = 1.0
//   - Top wall (y=NY-1): moving at u_lid, T = T_hot = 1.5
//
// Validates:
//   1. Linear velocity profile: u(y) = u_lid * y/h
//   2. Temperature profile with viscous dissipation:
//      T(y) = T_cold + (T_hot - T_cold) * y/h
//            + Pr * Ec * u_lid^2 * y/h * (1 - y/h)
//      where Ec = u_lid^2 / (cp * (T_hot - T_cold)) is the Eckert number.
//   3. EOS coupling: p = rho * R * T across the temperature gradient.
//
// At low Ma (0.1), viscous heating is small and the temperature profile
// is nearly linear. At higher Ma, the parabolic viscous heating term
// becomes significant.
//
// KNOWN LIMITATION: Same CAVITY wall-BC instability as CompressibleCavity.
// Wall nodes are never updated by collision/streaming, causing stale
// distributions that diverge around step 100-300.  Included as a
// validation SCAFFOLD for when the core solver wall-BC fix is implemented.
//
// Usage:
//   ./CompressibleCouette                          (default: Ma=0.1, 100x100)
//   ./CompressibleCouette [Ma] [max_steps] [output_dir]
// ==========================================================================

// Divergence check (NaN/Inf in distribution functions)
static bool check_divergence_cq(const LBMCapabilities& sys, int step) {
    int n_nodes = NX * NY;
    for (int n = 0; n < n_nodes; ++n) {
        if (sys.obstacle[n]) continue;
        const double* f_node = &sys.f[n * 9];
        for (int i = 0; i < 9; ++i) {
            double val = f_node[i];
            if (std::isnan(val) || std::isinf(val)) {
                std::cerr << "[COUETTE] DIVERGENCE at step " << step
                          << " (node " << n << ", dir " << i << ")" << std::endl;
                return true;
            }
        }
        const double* g_node = &sys.g_energy[n * 9];
        for (int i = 0; i < 9; ++i) {
            double val = g_node[i];
            if (std::isnan(val) || std::isinf(val)) {
                std::cerr << "[COUETTE] DIVERGENCE in energy at step " << step
                          << " (node " << n << ", dir " << i << ")" << std::endl;
                return true;
            }
        }
    }
    return false;
}

int main(int argc, char* argv[]) {
    std::cout << "==============================================" << std::endl;
    std::cout << " AK-Vortex: Compressible Couette Flow" << std::endl;
    std::cout << " Viscous Heating + EOS Validation" << std::endl;
    std::cout << "==============================================" << std::endl;

    // Parse arguments
    double ma = 0.1;
    int max_steps = 20000;
    int save_interval = 1000;
    std::string out_dir = "output/compressible_couette";

    if (argc > 1) ma = std::atof(argv[1]);
    if (argc > 2) max_steps = std::atoi(argv[2]);
    if (argc > 3) out_dir = argv[3];

    // Bounds validation
    if (ma < 0.01 || ma > 0.5) { std::cerr << "Ma must be 0.01-0.5" << std::endl; return -1; }
    if (max_steps < 1 || max_steps > 1000000) { std::cerr << "max_steps must be 1-1M" << std::endl; return -1; }

    // Grid dimensions
    int nx = 100;
    int ny = 100;

    // Temperature boundary conditions
    double t_cold = 1.0;
    double t_hot = 1.5;

    // EOS parameters
    double gamma = 1.4;
    double R_gas = 1.0 / 3.0;

    // Set global solver parameters
    NX = nx;
    NY = ny;
    g_compressible = true;
    g_gamma = gamma;
    g_R_gas = R_gas;
    g_T_ref = t_cold;
    g_case = CaseType::CAVITY;  // walls on all sides, lid at top

    // Create EOS and compute flow parameters
    IdealGasEOS eos(gamma, R_gas);
    double cs = eos.sound_speed(t_cold);    // sound speed at cold wall
    double u_lid = ma * cs;                 // lid velocity from Mach number
    double D = static_cast<double>(ny);     // characteristic length
    double nu = 1.0;                        // kinematic viscosity (chosen for stability)
    double tau = 0.5 + 3.0 * nu;            // relaxation time (tau = 3.5)
    double re = u_lid * D / nu;             // Reynolds number

    // Eckert number: Ec = u_lid^2 / (cp * delta_T)
    double cp = eos.cp;
    double delta_T = t_hot - t_cold;
    double ec = (delta_T > 0.0) ? (u_lid * u_lid) / (cp * delta_T) : 0.0;

    std::cout << "  Ma = " << ma << "  Re = " << re << std::endl;
    std::cout << "  Grid: " << nx << "x" << ny << std::endl;
    std::cout << "  u_lid = " << u_lid << "  cs = " << cs << std::endl;
    std::cout << "  T_cold = " << t_cold << "  T_hot = " << t_hot << std::endl;
    std::cout << "  nu = " << nu << "  tau = " << tau << std::endl;
    std::cout << "  cp = " << cp << "  Ec = " << ec << std::endl;
    std::cout << "  Pr = " << g_Pr << std::endl;
    std::cout << "  Steps: " << max_steps
              << "  Save every " << save_interval << std::endl;

    // Create output directory
    std::filesystem::create_directories(out_dir + "/frames");

    // Initialize solver system
    LBMCapabilities sys;
    sys.use_compressible = true;

    // Place walls on all 4 boundaries
    place_walls(sys);

    // Initialize with linear velocity profile and linear temperature gradient
    for (int y = 0; y < NY; ++y) {
        double frac = static_cast<double>(y) / static_cast<double>(NY - 1);
        double T_init = t_cold + (t_hot - t_cold) * frac;
        double u_init = u_lid * frac;  // linear velocity profile

        for (int x = 0; x < NX; ++x) {
            int idx = node_index(x, y);
            double* f_node = &sys.f[idx * 9];
            double* g_node = &sys.g_energy[idx * 9];

            double p_init = eos.pressure(1.0, T_init);
            double E_init = eos.total_energy(1.0, u_init, 0.0, T_init);

            for (int i = 0; i < 9; ++i) {
                f_node[i] = compute_equilibrium_compressible(i, 1.0, u_init, 0.0, p_init);
                g_node[i] = compute_energy_equilibrium(i, 1.0, E_init, u_init, 0.0);
            }
            sys.mach_field[idx] = eos.mach_number(u_init, 0.0, T_init);
            sys.temp_field[idx] = T_init;
        }
    }

    // Save metadata
    save_meta_json(out_dir, re, tau, u_lid, D, "compressible_couette", NX, NY);

    std::cout << "Running compressible Couette flow..." << std::endl;

    // Main time loop
    for (int step = 0; step <= max_steps; ++step) {
        // Divergence check every 100 steps
        if (step % 100 == 0 && step > 0 && check_divergence_cq(sys, step)) {
            std::cerr << "[COUETTE] Aborting at step " << step << std::endl;
            return -2;
        }

        // Advance one time step (enforce_lid sets top wall velocity)
        execute_time_step(sys, tau, u_lid);

        // Isothermal BCs: enforce temperature at wall-adjacent fluid nodes.
        // Bottom wall (y=0): T = T_cold
        // Top wall (y=NY-1): T = T_hot
        // These override the adiabatic bounce-back with the correct thermal state.
        {
            double rho_ref = 1.0;

            for (int x = 0; x < NX; ++x) {
                // Bottom wall: fluid node at y=1 adjacent to wall at y=0
                int idx_bot = node_index(x, 1);
                if (!sys.obstacle[idx_bot]) {
                    double E_cold = eos.total_energy(rho_ref, 0.0, 0.0, t_cold);
                    double* g_node = &sys.g_energy[idx_bot * 9];
                    for (int i = 0; i < 9; ++i) {
                        g_node[i] = compute_energy_equilibrium(
                            i, rho_ref, E_cold, 0.0, 0.0);
                    }
                }

                // Top wall: fluid node at y=NY-2 adjacent to wall at y=NY-1
                int idx_top = node_index(x, NY - 2);
                if (!sys.obstacle[idx_top]) {
                    double E_hot = eos.total_energy(rho_ref, 0.0, 0.0, t_hot);
                    double* g_node = &sys.g_energy[idx_top * 9];
                    for (int i = 0; i < 9; ++i) {
                        g_node[i] = compute_energy_equilibrium(
                            i, rho_ref, E_hot, 0.0, 0.0);
                    }
                }
            }
        }

        // Save frames at specified intervals
        if (step % save_interval == 0) {
            save_json_frame(sys, step, out_dir);
            save_binary_frame(sys, step, out_dir);

            // Print progress with mid-height diagnostics
            int mid_x = NX / 2;
            int mid_y = NY / 2;
            double rho_c, u_c, v_c;
            compute_macros(&sys.f[node_index(mid_x, mid_y) * 9], rho_c, u_c, v_c);
            double T_c = sys.temp_field[node_index(mid_x, mid_y)];

            // Analytical velocity at mid-height: u = u_lid * 0.5
            double u_analytical = u_lid * 0.5;
            // Analytical temperature at mid-height (linear + viscous heating)
            double T_analytical = t_cold + delta_T * 0.5
                                + g_Pr * ec * u_lid * u_lid * 0.25;

            std::cout << "  step " << std::setw(6) << step
                      << "  u_c=" << std::fixed << std::setprecision(6) << u_c
                      << "  (analytical=" << u_analytical << ")"
                      << "  T_c=" << T_c
                      << "  (analytical=" << std::setprecision(4) << T_analytical << ")"
                      << std::endl;
        }
    }

    // Write final vertical profile for validation
    std::string profile_file = out_dir + "/centerline.csv";
    std::ofstream csv_out(profile_file);
    csv_out << "y,u_lbm,T_lbm,u_analytical,T_analytical\n";
    int mid_x = NX / 2;
    for (int y = 0; y < NY; ++y) {
        double frac = static_cast<double>(y) / static_cast<double>(NY - 1);
        int idx = node_index(mid_x, y);
        double rho, u, v;
        compute_macros(&sys.f[idx * 9], rho, u, v);
        double T_val = sys.temp_field[idx];

        // Analytical solutions
        double u_analytical = u_lid * frac;
        double T_analytical = t_cold + delta_T * frac
                            + g_Pr * ec * u_lid * u_lid * frac * (1.0 - frac);

        csv_out << y << "," << u << "," << T_val
                << "," << u_analytical << "," << T_analytical << "\n";
    }

    std::cout << "==============================================" << std::endl;
    std::cout << " Compressible Couette flow complete." << std::endl;
    std::cout << "  Ma = " << ma << "  Re = " << re << std::endl;
    std::cout << "  Grid = " << NX << "x" << NY << std::endl;
    std::cout << "  Steps = " << max_steps << std::endl;
    std::cout << "  Profile saved to " << profile_file << std::endl;
    std::cout << "==============================================" << std::endl;

    return 0;
}
