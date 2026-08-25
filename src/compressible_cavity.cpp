#include "lbm.hpp"
#include <iostream>
#include <iomanip>
#include <cmath>
#include <string>
#include <filesystem>

// ==========================================================================
// Compressible Lid-Driven Cavity -- Density/Temperature Variation Validation
// ==========================================================================
// Validates the compressible DDF solver against the incompressible limit
// at low Mach number (Ma = 0.3). At low Ma, density and temperature
// variations should be small (< 5%), and the velocity field should
// closely match the incompressible Ghia et al. (1982) benchmark.
//
// Key physics captured:
//   - EOS coupling: p = rho * R * T
//   - Temperature variation from viscous dissipation
//   - Density variation from pressure field
//   - Moving wall (lid) boundary condition with compressible correction
//
// The g_energy boundary conditions have been fixed in the core solver
// (lbm.hpp execute_time_step). The isothermal wall BC enforcement at
// wall-adjacent fluid nodes is applied inside execute_time_step for the
// CAVITY case, so this entry point no longer needs to do it manually.
//
// Usage:
//   ./CompressibleCavity                            (default: Ma=0.3, Re=100, 256x256)
//   ./CompressibleCavity [Ma] [Re] [max_steps] [output_dir]
// ==========================================================================

// Divergence check (NaN/Inf in distribution functions)
static bool check_divergence_cc(const LBMCapabilities& sys, int step) {
    int n_nodes = NX * NY;
    for (int n = 0; n < n_nodes; ++n) {
        if (sys.obstacle[n]) continue;
        const double* f_node = &sys.f[n * 9];
        for (int i = 0; i < 9; ++i) {
            double val = f_node[i];
            if (std::isnan(val) || std::isinf(val)) {
                std::cerr << "[CAVITY] DIVERGENCE at step " << step
                          << " (node " << n << ", dir " << i << ")" << std::endl;
                return true;
            }
        }
        const double* g_node = &sys.g_energy[n * 9];
        for (int i = 0; i < 9; ++i) {
            double val = g_node[i];
            if (std::isnan(val) || std::isinf(val)) {
                std::cerr << "[CAVITY] DIVERGENCE in energy at step " << step
                          << " (node " << n << ", dir " << i << ")" << std::endl;
                return true;
            }
        }
    }
    return false;
}

int main(int argc, char* argv[]) {
    std::cout << "==============================================" << std::endl;
    std::cout << " AK-Vortex: Compressible Lid-Driven Cavity" << std::endl;
    std::cout << " Compressible D2Q9 MRT + DDF Energy" << std::endl;
    std::cout << "==============================================" << std::endl;

    // Parse arguments
    double ma = 0.3;
    double re = 100.0;
    int max_steps = 50000;
    int save_interval = 1000;
    std::string out_dir = "output/compressible_cavity";

    if (argc > 1) ma = std::atof(argv[1]);
    if (argc > 2) re = std::atof(argv[2]);
    if (argc > 3) max_steps = std::atoi(argv[3]);
    if (argc > 4) out_dir = argv[4];

    // Bounds validation
    if (ma < 0.01 || ma > 0.5) { std::cerr << "Ma must be 0.01-0.5" << std::endl; return -1; }
    if (re <= 0.0) { std::cerr << "Re must be > 0" << std::endl; return -1; }
    if (max_steps < 1 || max_steps > 1000000) { std::cerr << "max_steps must be 1-1M" << std::endl; return -1; }

    // Grid dimensions
    int nx = 256;
    int ny = 256;

    // Set global solver parameters
    NX = nx;
    NY = ny;
    g_compressible = true;
    g_gamma = 1.4;
    g_R_gas = 1.0 / 3.0;   // cs^2 for D2Q9
    g_T_ref = 1.0;
    g_case = CaseType::CAVITY;

    // Create EOS and compute flow parameters
    IdealGasEOS eos(g_gamma, g_R_gas);
    double cs = eos.sound_speed(g_T_ref);  // lattice sound speed
    double u_lid = ma * cs;                // lid velocity from Mach number
    double D = static_cast<double>(ny);    // characteristic length = cavity height
    double nu = u_lid * D / re;            // kinematic viscosity
    double tau = 0.5 + 3.0 * nu;           // relaxation time

    std::cout << "  Ma = " << ma << "  Re = " << re << std::endl;
    std::cout << "  Grid: " << nx << "x" << ny << std::endl;
    std::cout << "  u_lid = " << u_lid << "  cs = " << cs << std::endl;
    std::cout << "  nu = " << nu << "  tau = " << tau << std::endl;
    std::cout << "  gamma = " << g_gamma << "  R = " << g_R_gas
              << "  T_ref = " << g_T_ref << std::endl;
    std::cout << "  Steps: " << max_steps
              << "  Save every " << save_interval << std::endl;

    // Auto-LES for high Re
    if (tau < 0.55) {
        g_use_les = true;
        std::cout << "  Auto-LES enabled (tau=" << tau << " < 0.55)" << std::endl;
    }

    // Create output directory
    std::filesystem::create_directories(out_dir + "/frames");

    // Initialize solver system
    LBMCapabilities sys;
    sys.use_compressible = true;

    // Place walls on all 4 boundaries
    place_walls(sys);

    // Initialize to rest at reference temperature
    initialize_compressible(sys, eos, g_T_ref, 0.0, 0.0);

    // Save metadata
    save_meta_json(out_dir, re, tau, u_lid, D, "compressible_cavity", NX, NY);

    std::cout << "Running compressible cavity..." << std::endl;

    // Main time loop
    for (int step = 0; step <= max_steps; ++step) {
        // Divergence check every 100 steps
        if (step % 100 == 0 && step > 0 && check_divergence_cc(sys, step)) {
            std::cerr << "[CAVITY] Aborting at step " << step << std::endl;
            return -2;
        }

        // Advance one time step (enforce_lid + isothermal g_energy BCs
        // are applied inside execute_time_step for CAVITY case)
        execute_time_step(sys, tau, u_lid);

        // Save frames at specified intervals
        if (step % save_interval == 0) {
            save_json_frame(sys, step, out_dir);
            save_binary_frame(sys, step, out_dir);

            // Print progress with centerline diagnostics
            int mid_x = NX / 2;
            int mid_y = NY / 2;
            double rho_c, u_c, v_c;
            compute_macros(&sys.f[node_index(mid_x, mid_y) * 9], rho_c, u_c, v_c);
            double T_c = sys.temp_field[node_index(mid_x, mid_y)];
            double Ma_c = sys.mach_field[node_index(mid_x, mid_y)];
            std::cout << "  step " << std::setw(6) << step
                      << "  rho_c=" << std::fixed << std::setprecision(4) << rho_c
                      << "  u_c=" << u_c
                      << "  T_c=" << T_c
                      << "  Ma_c=" << Ma_c << std::endl;
        }
    }

    // Write final centerline profiles for validation
    std::string profile_file = out_dir + "/centerline.csv";
    std::ofstream csv_out(profile_file);
    csv_out << "y,u_centerline,v_centerline,rho_centerline,T_centerline\n";
    int mid_x = NX / 2;
    for (int y = 0; y < NY; ++y) {
        int idx = node_index(mid_x, y);
        double rho, u, v;
        compute_macros(&sys.f[idx * 9], rho, u, v);
        double T_val = sys.temp_field[idx];
        csv_out << y << "," << u << "," << v << "," << rho << "," << T_val << "\n";
    }

    std::cout << "==============================================" << std::endl;
    std::cout << " Compressible cavity complete." << std::endl;
    std::cout << "  Ma = " << ma << "  Re = " << re << std::endl;
    std::cout << "  Grid = " << NX << "x" << NY << std::endl;
    std::cout << "  Steps = " << max_steps << std::endl;
    std::cout << "  Profile saved to " << profile_file << std::endl;
    std::cout << "==============================================" << std::endl;

    return 0;
}
