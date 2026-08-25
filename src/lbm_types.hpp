#pragma once
#include <vector>
#include <array>
#include <cmath>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <string>

// ==========================================================================
// D2Q9 LATTICE BOLTZMANN -- Type definitions and lattice constants
// ==========================================================================

// Grid dimensions (runtime variables, set by entry point)
inline int NX = 1200;
inline int NY = 600;
constexpr int NUM_DIRECTIONS = 9;

// Simulation case type
enum class CaseType { CYLINDER, CAVITY, STEP,
                      CYLINDER_NEAR_WALL, SIDE_BY_SIDE,
                      ROTATING_CYLINDER, ORIFICE_PLATE, URBAN_CITYGRID,
                      CUSTOM_GEOMETRY };

// Collision operator type
enum class CollisionType { MRT, BGK };
inline CollisionType g_collision = CollisionType::MRT;   // MRT default, BGK fallback
inline CaseType g_case = CaseType::CYLINDER;

// Smagorinsky LES subgrid-scale model (Phase 1)
inline bool g_use_les = false;          // toggle LES on/off (default off)
inline double g_cs = 0.12;              // Smagorinsky constant (typical 0.1-0.2)

// Compressible flow parameters (HDDF approach)
inline bool g_compressible = false;          // toggle compressible mode
inline double g_gamma = 1.4;                 // specific heat ratio (Cp/Cv)
inline double g_R_gas = 1.0 / 3.0;           // specific gas constant = cs^2 (lattice units)
inline double g_Pr = 0.71;                   // Prandtl number
inline double g_T_ref = 1.0;                 // reference temperature (lattice units)

// Wall function parameters (Phase 2: wall-bounded turbulence)
struct WallFunctionParams {
    double kappa = 0.41;       // von Karman constant
    double B = 5.0;            // log-law additive constant (smooth wall)
    double y_plus_min = 30.0;  // minimum y+ for wall function applicability
    bool enabled = false;
};
inline WallFunctionParams g_wf;

// Step geometry (set by step.cpp main(), used by BC enforcement)
inline int g_step_h_step = -1;          // step height in cells
inline int g_step_h_inlet = -1;         // inlet height in cells

// Urban city grid inlet direction (0=East, 1=South, 2=West)
inline int g_inlet_dir = 0;

// ------------------------------------------------------------------
// D2Q9 velocity vectors (cx[i], cy[i]) for i = 0..8
// Index convention:
//   6  2  5
//   3  0  1
//   7  4  8
// ------------------------------------------------------------------
constexpr std::array<int, 9> cx = { 0,  1,  0, -1,  0,  1, -1, -1,  1 };
constexpr std::array<int, 9> cy = { 0,  0,  1,  0, -1,  1,  1, -1, -1 };

// D2Q9 quadrature weights
constexpr std::array<double, 9> weights = {
    4.0 / 9.0,                       // i=0  (rest)
    1.0 / 9.0, 1.0 / 9.0,           // i=1,3 (axial)
    1.0 / 9.0, 1.0 / 9.0,           // i=2,4 (axial)
    1.0 / 36.0, 1.0 / 36.0,         // i=5,7 (diagonal)
    1.0 / 36.0, 1.0 / 36.0          // i=6,8 (diagonal)
};

// Inverse direction mapping for bounce-back
// bounce_back[i] gives the direction index opposite to i
constexpr std::array<int, 9> bounce_back = { 0, 3, 4, 1, 2, 7, 8, 5, 6 };

// ------------------------------------------------------------------
// MRT relaxation parameters (d'Humieres 2002)
// ------------------------------------------------------------------
struct MRTParams {
    // s_shear = 1/tau controls physical viscosity (same as BGK)
    // s_bulk controls bulk viscosity (tune for stability, typical 1.0-1.5)
    // s_normal controls ghost modes (typically 1.0 = fully relax)
    double s_shear;    // s_7 = s_8 = pxx, pxy
    double s_bulk;     // s_1 = e,  s_2 = epsilon
    double s_normal;   // s_4 = qx, s_6 = qy

    // Construct from tau (d'Humieres 2002):
    //   s_shear = 1/tau    -- controls shear viscosity (same as BGK)
    //   s_bulk  = 1.2      -- fixed bulk viscosity for stability
    //   s_normal = 1.0     -- fully relax ghost modes
    static MRTParams from_tau(double tau) {
        double s = 1.0 / tau;
        auto clamp = [](double x) { return (x < 0.5) ? 0.5 : ((x > 1.99) ? 1.99 : x); };
        return { clamp(s), 1.2, 1.0 };
    }
};

// ------------------------------------------------------------------
// 1D index helpers
// ------------------------------------------------------------------
inline int node_index(int x, int y) {
    return y * NX + x;
}

// ------------------------------------------------------------------
// Interpolated bounce-back geometry descriptor
// Describes the obstacle surface for computing q = boundary distance
// ------------------------------------------------------------------
struct BounceBackGeometry {
    // Cylinder (single cylinder mode, used by most cases)
    double cx = 0.0, cy = 0.0, radius = 0.0;

    // Multi-cylinder support (for side-by-side cylinders)
    struct CylinderInfo { double cx, cy, radius; };
    std::vector<CylinderInfo> cylinders;

    // Polygon vertices (closed polygon, first != last)
    std::vector<std::pair<double,double>> poly_vertices;
    bool is_polygon = false;

    // Moving boundary (Ladd 1994)
    bool has_moving_wall = false;
    double omega = 0.0;           // angular velocity (rad/lattice-time)
    double rot_cx = 0.0, rot_cy = 0.0;  // rotation center

    bool is_valid() const { return radius > 0.0 || !cylinders.empty() || is_polygon; }

    // Compute wall velocity at a point for rotating cylinder
    // u_wall = omega * r_hat (tangential velocity)
    void compute_wall_velocity(double px, double py,
                               double& u_wall_x, double& u_wall_y) const {
        if (!has_moving_wall) { u_wall_x = 0.0; u_wall_y = 0.0; return; }
        double dx = px - rot_cx;
        double dy = py - rot_cy;
        // Tangential velocity: u = omega * (-dy, dx)
        u_wall_x = -omega * dy;
        u_wall_y =  omega * dx;
    }

    // Compute q for a single cylinder centered at (cx0, cy0) with radius r0
    static double q_cylinder_at(double xf, double yf, int i,
                                 double cx0, double cy0, double r0) {
        double dx = xf - cx0;
        double dy = yf - cy0;
        double ex = static_cast<double>(::cx[i]);
        double ey = static_cast<double>(::cy[i]);
        double len2 = ex*ex + ey*ey;

        double b = 2.0 * (dx*ex + dy*ey);
        double c = dx*dx + dy*dy - r0*r0;
        double disc = b*b - 4.0*len2*c;

        if (disc < 0.0) return 1.0;

        double sqrt_disc = std::sqrt(disc);
        double t1 = (-b - sqrt_disc) / (2.0 * len2);
        double t2 = (-b + sqrt_disc) / (2.0 * len2);

        if (t1 > 0.0 && t1 <= 1.0) return t1;
        if (t2 > 0.0 && t2 <= 1.0) return t2;
        return 1.0;
    }

    // Compute normalized boundary distance q along direction i
    // from fluid node (xf, yf) toward the obstacle
    double q_cylinder(double xf, double yf, int i) const {
        // Multi-cylinder mode: find nearest cylinder (smallest q)
        if (!cylinders.empty()) {
            double q_min = 1.0;
            for (const auto& cyl : cylinders) {
                double q = q_cylinder_at(xf, yf, i, cyl.cx, cyl.cy, cyl.radius);
                if (q < q_min) q_min = q;
            }
            return q_min;
        }
        // Single cylinder mode (legacy)
        return q_cylinder_at(xf, yf, i, cx, cy, radius);
    }

    // Compute q for a polygon boundary using line-segment intersection
    // Ray from (xf, yf) in direction i intersects polygon edges
    // Returns smallest positive t <= 1.0
    double q_polygon(double xf, double yf, int i) const {
        double ex = static_cast<double>(::cx[i]);
        double ey = static_cast<double>(::cy[i]);
        int n = static_cast<int>(poly_vertices.size());
        if (n < 3) return 1.0;

        double best_t = 1.0;
        for (int v = 0; v < n; ++v) {
            int v2 = (v + 1) % n;
            double x1 = poly_vertices[v].first;
            double y1 = poly_vertices[v].second;
            double x2 = poly_vertices[v2].first;
            double y2 = poly_vertices[v2].second;

            double dx_e = x2 - x1;
            double dy_e = y2 - y1;
            double denom = ex * dy_e - ey * dx_e;
            if (std::abs(denom) < 1e-15) continue;  // parallel or near-parallel

            double t = ((x1 - xf) * dy_e - (y1 - yf) * dx_e) / denom;
            double s = ((x1 - xf) * ey - (y1 - yf) * ex) / denom;

            if (t > 0.0 && t <= best_t && s >= 0.0 && s <= 1.0) {
                best_t = t;
            }
        }
        return best_t;
    }

    // Unified q computation
    double compute_q(double xf, double yf, int i) const {
        if (is_polygon) return q_polygon(xf, yf, i);
        return q_cylinder(xf, yf, i);
    }

    // Check if Van Driest / Mei schemes should be used
    // Default true: Mei/Filippova-Hanel (1999/1998) interpolated bounce-back.
    // Unconditionally stable for all q in [0,1], more accurate than Bouzidi (2001).
    bool use_mei_bb = true;
};

// ------------------------------------------------------------------
// System state: flat 1D arrays for cache efficiency
// ------------------------------------------------------------------
struct LBMCapabilities {
    std::vector<double> f;          // current distribution f[node * 9 + i]
    std::vector<double> f_next;     // buffer for next timestep
    std::vector<uint8_t> obstacle;  // true if node is inside obstacle
    std::vector<double> wall_dist;  // distance to nearest wall (lattice units)

    // Thermal LBM (Upgrade 4): double distribution function
    std::vector<double> g_thermal;       // temperature distribution g[node * 9 + i]
    std::vector<double> g_thermal_next;  // temperature buffer
    bool use_thermal = false;            // enable thermal solver
    double T_ref = 1.0;                  // reference temperature (lattice units)
    double T_wall = 1.0;                 // wall temperature for isothermal BC
    double alpha = 0.1666666667;         // thermal diffusivity (Pr = nu/alpha)
    double omega_k = 1.0;                // thermal relaxation rate = 1/(0.5 + 3*alpha)
    double beta = 0.0;                   // thermal expansion coefficient (Boussinesq)
    double g_buoyancy = 0.0;             // gravitational acceleration for buoyancy

    // Compressible flow: total energy distribution (HDDF)
    std::vector<double> g_energy;        // total energy distribution g[node * 9 + i]
    std::vector<double> g_energy_next;   // energy buffer for streaming
    bool use_compressible = false;       // enable compressible solver
    std::vector<double> mach_field;      // Mach number at each node (for output)
    std::vector<double> temp_field;      // temperature at each node (for output)

    std::vector<double> fx_body;    // cumulative drag force on obstacle
    std::vector<double> fy_body;    // cumulative lift force on obstacle

    BounceBackGeometry bb_geom;     // for interpolated bounce-back
    double body_force_x = 0.0;      // body force for periodic channel flows

    LBMCapabilities() {
        int n_nodes = NX * NY;
        f.resize(n_nodes * NUM_DIRECTIONS, 0.0);
        f_next.resize(n_nodes * NUM_DIRECTIONS, 0.0);
        obstacle.resize(n_nodes, false);
        wall_dist.resize(n_nodes, 0.0);
        // Initialize g_i to thermal equilibrium at T=1.0, u=0, v=0
        // g_i^eq = w_i * T, so T = sum(g_i) = sum(w_i) = 1.0
        g_thermal.resize(n_nodes * NUM_DIRECTIONS, 0.0);
        g_thermal_next.resize(n_nodes * NUM_DIRECTIONS, 0.0);
        for (int n = 0; n < n_nodes; ++n) {
            for (int i = 0; i < NUM_DIRECTIONS; ++i) {
                g_thermal[n * NUM_DIRECTIONS + i] = weights[i];
            }
        }
        // Compressible flow: initialize g_energy to equilibrium at T_ref, u=0, v=0
        // E = rho * cv * T = 1.0 * cv * T_ref (default cv=2.5 for gamma=1.4, R=1.0)
        g_energy.resize(n_nodes * NUM_DIRECTIONS, 0.0);
        g_energy_next.resize(n_nodes * NUM_DIRECTIONS, 0.0);
        mach_field.resize(n_nodes, 0.0);
        temp_field.resize(n_nodes, g_T_ref);
        // Initialize to energy equilibrium at reference state
        for (int n = 0; n < n_nodes; ++n) {
            double E_ref = (1.0 / (g_gamma - 1.0)) * g_T_ref;  // rho=1, u=0
            for (int i = 0; i < NUM_DIRECTIONS; ++i) {
                g_energy[n * NUM_DIRECTIONS + i] = weights[i] * E_ref;
            }
        }
        reset_forces();
    }

    void reset_forces() {
        fx_body.assign(NX * NY, 0.0);
        fy_body.assign(NX * NY, 0.0);
    }
};

// ------------------------------------------------------------------
// Wall distance computation via multi-source BFS from obstacle nodes.
// Returns distance in lattice units (grid spacing = 1.0).
// Used for Van Driest LES damping and wall function BCs.
// Uses a proper queue-based BFS for O(N) performance instead of
// the previous O(N^2) Bellman-Ford relaxation.
// ------------------------------------------------------------------
inline void compute_wall_distance(LBMCapabilities& sys) {
    static bool cached = false;
    if (cached) return;
    cached = true;

    int n_nodes = NX * NY;
    auto& dist = sys.wall_dist;
    for (int i = 0; i < n_nodes; ++i) {
        dist[i] = sys.obstacle[i] ? 0.0 : 1e9;
    }

    // Multi-source BFS: seed queue with all obstacle neighbor nodes
    std::vector<int> queue;
    queue.reserve(n_nodes);
    for (int y = 0; y < NY; ++y) {
        for (int x = 0; x < NX; ++x) {
            int idx = node_index(x, y);
            if (!sys.obstacle[idx]) continue;
            // Enqueue fluid neighbors of obstacle nodes at distance 1.0
            int dx4[4] = {-1, 1, 0, 0};
            int dy4[4] = {0, 0, -1, 1};
            for (int k = 0; k < 4; ++k) {
                int nx = x + dx4[k];
                int ny = y + dy4[k];
                if (nx < 0 || nx >= NX || ny < 0 || ny >= NY) continue;
                int nidx = node_index(nx, ny);
                if (sys.obstacle[nidx]) continue;
                if (dist[nidx] > 1.0) {
                    dist[nidx] = 1.0;
                    queue.push_back(nidx);
                }
            }
        }
    }

    // BFS propagation
    int head = 0;
    int dx4[4] = {-1, 1, 0, 0};
    int dy4[4] = {0, 0, -1, 1};
    while (head < static_cast<int>(queue.size())) {
        int idx = queue[head++];
        int x = idx % NX;
        int y = idx / NX;
        double d = dist[idx];
        for (int k = 0; k < 4; ++k) {
            int nx = x + dx4[k];
            int ny = y + dy4[k];
            if (nx < 0 || nx >= NX || ny < 0 || ny >= NY) continue;
            int nidx = node_index(nx, ny);
            if (sys.obstacle[nidx]) continue;
            double nd = d + 1.0;
            if (nd < dist[nidx]) {
                dist[nidx] = nd;
                queue.push_back(nidx);
            }
        }
    }
}

// ------------------------------------------------------------------
// Equilibrium distribution: f_i^eq = w_i * rho * (1 + 3 e.u + 4.5 (e.u)^2 - 1.5 u.u)
// ------------------------------------------------------------------
inline double compute_equilibrium(int i, double rho, double u, double v) {
    double edotc = cx[i] * u + cy[i] * v;
    double u2 = u * u + v * v;
    return weights[i] * rho * (1.0 + 3.0 * edotc + 4.5 * edotc * edotc - 1.5 * u2);
}

// ------------------------------------------------------------------
// Macroscopic properties from distribution moments
// ------------------------------------------------------------------
inline void compute_macros(const double* f_node, double& rho, double& u, double& v) {
    rho = 0.0;
    double mx = 0.0, my = 0.0;
    for (int i = 0; i < 9; ++i) {
        rho += f_node[i];
        mx   += f_node[i] * cx[i];
        my   += f_node[i] * cy[i];
    }
    u = mx / rho;
    v = my / rho;
}
