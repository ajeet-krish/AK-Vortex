// Quick diagnostic: test that save_binary_frame writes non-zero velocity data
#include "lbm.hpp"
#include <iostream>
#include <cstdio>
#include <cstring>

int main() {
    NX = 200;
    NY = 100;
    g_case = CaseType::CYLINDER;
    g_use_les = false;

    LBMCapabilities system;

    // Place a cylinder
    place_cylinder(system, 50, 50, 15);

    // Initialize with equilibrium at u_inflow = 0.1
    double u_inflow = 0.1;
    for (int n = 0; n < NX * NY; ++n) {
        double* f_node = &system.f[n * 9];
        for (int i = 0; i < 9; ++i) {
            f_node[i] = compute_equilibrium(i, 1.0, u_inflow, 0.0);
        }
    }

    // Run 100 time steps
    double tau = 0.68;
    for (int step = 0; step < 100; ++step) {
        execute_time_step(system, tau, u_inflow);
    }

    // Check f values at a few fluid nodes
    std::cout << "=== Pre-save diagnostics ===" << std::endl;
    int test_nodes[][2] = {{10,50}, {100,50}, {150,50}, {10,10}};
    for (auto& tn : test_nodes) {
        int x = tn[0], y = tn[1];
        int idx = node_index(x, y);
        if (system.obstacle[idx]) {
            std::cout << "  (" << x << "," << y << "): OBSTACLE" << std::endl;
            continue;
        }
        double rho, u, v;
        compute_macros(&system.f[idx * 9], rho, u, v);
        double speed = std::sqrt(u*u + v*v);
        std::cout << "  (" << x << "," << y << "): rho=" << rho
                  << " u=" << u << " v=" << v << " speed=" << speed
                  << " f[0]=" << system.f[idx*9+0]
                  << " f[1]=" << system.f[idx*9+1] << std::endl;
    }

    // Save binary frame
    std::string out_dir = "/tmp/test_ak_vortex";
    std::filesystem::create_directories(out_dir + "/frames");
    save_binary_frame(system, 100, out_dir);

    // Read it back and verify
    std::string fname = out_dir + "/frames/frame_100.bin";
    FILE* fp = fopen(fname.c_str(), "rb");
    if (!fp) {
        std::cerr << "Failed to open " << fname << std::endl;
        return 1;
    }

    // Read header
    uint32_t header[6];
    fread(header, sizeof(uint32_t), 6, fp);
    uint32_t nx_ds = header[2];
    uint32_t ny_ds = header[3];
    uint32_t n_channels = header[4];
    std::cout << "\n=== Binary frame ===" << std::endl;
    std::cout << "  magic=0x" << std::hex << header[0] << std::dec
              << " version=" << header[1]
              << " nx=" << nx_ds << " ny=" << ny_ds
              << " channels=" << n_channels << std::endl;

    int n = nx_ds * ny_ds;
    std::vector<float> data(n);
    float u_min = 1e9, u_max = -1e9;
    float v_min = 1e9, v_max = -1e9;
    float p_min = 1e9, p_max = -1e9;
    float obs_min = 1e9, obs_max = -1e9;

    // u channel
    fread(data.data(), sizeof(float), n, fp);
    for (int i = 0; i < n; ++i) {
        if (std::isfinite(data[i])) {
            if (data[i] < u_min) u_min = data[i];
            if (data[i] > u_max) u_max = data[i];
        }
    }
    std::cout << "  u: [" << u_min << ", " << u_max << "]" << std::endl;

    // v channel
    fread(data.data(), sizeof(float), n, fp);
    for (int i = 0; i < n; ++i) {
        if (std::isfinite(data[i])) {
            if (data[i] < v_min) v_min = data[i];
            if (data[i] > v_max) v_max = data[i];
        }
    }
    std::cout << "  v: [" << v_min << ", " << v_max << "]" << std::endl;

    // p channel
    fread(data.data(), sizeof(float), n, fp);
    for (int i = 0; i < n; ++i) {
        if (std::isfinite(data[i])) {
            if (data[i] < p_min) p_min = data[i];
            if (data[i] > p_max) p_max = data[i];
        }
    }
    std::cout << "  p: [" << p_min << ", " << p_max << "]" << std::endl;

    // skip omega
    fseek(fp, n * sizeof(float), SEEK_CUR);

    // obstacle channel
    fread(data.data(), sizeof(float), n, fp);
    for (int i = 0; i < n; ++i) {
        if (data[i] < obs_min) obs_min = data[i];
        if (data[i] > obs_max) obs_max = data[i];
    }
    std::cout << "  obstacle: [" << obs_min << ", " << obs_max << "]" << std::endl;

    fclose(fp);

    // Summary
    bool ok = (u_max > 0.001 && v_max > 0.001);
    std::cout << "\n=== RESULT: " << (ok ? "PASS (non-zero velocity)" : "FAIL (zero velocity)") << " ===" << std::endl;
    return ok ? 0 : 1;
}
