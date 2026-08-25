#pragma once

#ifdef __cplusplus
extern "C" {
#endif

void reset_solver_state();

int lbm_solve_c(
    int nx, int ny,
    double re, double u_inflow,
    int max_steps, int save_interval,
    const char* output_dir,
    const char* case_type
);

int lbm_solve_geometry(
    int nx, int ny,
    double re, double u_inflow,
    int max_steps, int save_interval,
    const char* output_dir,
    const char* geometry_json,
    const char* mesh_shape  // "cartesian" (default/NULL), "c_grid", "o_grid"
);

// Compressible flow solver using HDDF (Hybrid Double Distribution Function).
// Two coupled D2Q9 distributions: f_i (momentum) + g_i (total energy).
// mach: target Mach number (0.1 - 0.4, D2Q9 limit)
// gamma: ratio of specific heats (1.4 for air)
// t_ref: reference temperature (lattice units, typically 1.0)
int lbm_solve_compressible(
    int nx, int ny,
    double re, double u_inflow,
    double mach, double gamma, double t_ref,
    int max_steps, int save_interval,
    const char* output_dir,
    const char* geometry_json,
    const char* mesh_shape
);

int lbm_write_vtk(
    const char* source_dir,
    int step,
    const char* dest_path
);

int lbm_run_sweep(
    int nx, int ny,
    double re_min, double re_max, int re_steps,
    double u_inflow,
    int max_steps, int save_interval,
    const char* output_dir,
    const char* geometry_json
);

int lbm_run_gci(
    int nx_base, int ny_base,
    double re, double u_inflow,
    int max_steps, int save_interval,
    double refinement_ratio,
    const char* output_dir,
    const char* geometry_json
);

// Rotating cylinder with Ladd (1994) moving boundary.
// omega_ratio is the dimensionless spin ratio S = u_surface / u_inflow.
int lbm_solve_rotating_cylinder(
    int nx, int ny,
    double re, double u_inflow,
    double omega_ratio,
    int max_steps, int save_interval,
    const char* output_dir
);

// Urban city grid with configurable inlet direction.
// inlet_dir: 0=East (left-to-right), 1=South (bottom-to-top), 2=West (right-to-left).
int lbm_solve_citygrid(
    int nx, int ny,
    double re, double u_inflow,
    int inlet_dir,
    int max_steps, int save_interval,
    const char* output_dir
);

void lbm_set_cancel_flag(bool cancel);

void lbm_save_binary_frame(void* system, int step, const char* output_dir);

// Callback invoked after each binary frame is saved.
typedef void (*lbm_frame_callback_t)(int step);

// Register a callback. Pass NULL to unregister.
void lbm_register_frame_callback(lbm_frame_callback_t cb);

#ifdef __cplusplus
}
#endif
