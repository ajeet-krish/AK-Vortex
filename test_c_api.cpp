// Test the C API functions used by Tauri
#include "lbm.hpp"
#include <iostream>
#include <cstdio>
#include <cstring>
#include <cstdlib>

extern "C" {
    // Include the solver C API declarations
    #include "solver_c_api.h"
}

int main(int argc, char* argv[]) {
    const char* out_dir = "/tmp/test_ak_vortex_api";
    std::filesystem::create_directories(out_dir);

    // Simulate a custom geometry with a circle
    const char* geometry_json = R"([{"type":"circle","x":100,"y":50,"radius":15}])";

    std::cout << "=== Testing lbm_solve_geometry ===" << std::endl;
    int result = lbm_solve_geometry(
        200, 100,   // nx, ny
        100.0,      // re
        0.1,        // u_inflow
        100,        // max_steps
        50,         // save_interval
        out_dir,
        geometry_json,
        NULL        // mesh_shape (default Cartesian)
    );
    std::cout << "  Result: " << result << std::endl;

    // Read back the binary frame and check
    std::string fname = std::string(out_dir) + "/frames/frame_100.bin";
    FILE* fp = fopen(fname.c_str(), "rb");
    if (!fp) {
        std::cerr << "  FAILED: Cannot open " << fname << std::endl;
        return 1;
    }

    uint32_t header[6];
    fread(header, sizeof(uint32_t), 6, fp);
    uint32_t nx_ds = header[2];
    uint32_t ny_ds = header[3];
    int n = nx_ds * ny_ds;
    std::cout << "  Frame: " << nx_ds << "x" << ny_ds << std::endl;

    // Read u channel
    std::vector<float> data(n);
    fread(data.data(), sizeof(float), n, fp);
    float u_min = 1e9, u_max = -1e9;
    for (int i = 0; i < n; ++i) {
        if (std::isfinite(data[i])) {
            if (data[i] < u_min) u_min = data[i];
            if (data[i] > u_max) u_max = data[i];
        }
    }
    std::cout << "  u: [" << u_min << ", " << u_max << "]" << std::endl;

    // Read v channel
    fread(data.data(), sizeof(float), n, fp);
    float v_min = 1e9, v_max = -1e9;
    for (int i = 0; i < n; ++i) {
        if (std::isfinite(data[i])) {
            if (data[i] < v_min) v_min = data[i];
            if (data[i] > v_max) v_max = data[i];
        }
    }
    std::cout << "  v: [" << v_min << ", " << v_max << "]" << std::endl;

    // Read p channel
    fread(data.data(), sizeof(float), n, fp);
    float p_min = 1e9, p_max = -1e9;
    for (int i = 0; i < n; ++i) {
        if (std::isfinite(data[i])) {
            if (data[i] < p_min) p_min = data[i];
            if (data[i] > p_max) p_max = data[i];
        }
    }
    std::cout << "  p: [" << p_min << ", " << p_max << "]" << std::endl;

    fclose(fp);

    bool ok = (u_max > 0.001 && v_max > 0.001);
    std::cout << "\n=== RESULT: " << (ok ? "PASS" : "FAIL (zero velocity)") << " ===" << std::endl;
    return ok ? 0 : 1;
}
