#pragma once
#include <cmath>

// ==========================================================================
// Ideal Gas Equation of State (HDDF compressible LBM)
// Provides pressure, temperature, energy, and speed of sound
// for the double distribution function (DDF) compressible solver.
// ==========================================================================

struct IdealGasEOS {
    double gamma;  // Cp/Cv (1.4 for air)
    double R;      // specific gas constant (lattice units)
    double cv;     // R / (gamma - 1)
    double cp;     // gamma * cv

    // Construct with gamma and R (R = cs^2 = 1/3 for D2Q9 lattice consistency)
    IdealGasEOS(double gamma_val = 1.4, double R_val = 1.0 / 3.0)
        : gamma(gamma_val), R(R_val),
          cv(R_val / (gamma_val - 1.0)), cp(gamma_val * cv) {
        if (gamma_val <= 1.0) {
            // Fallback to safe values
            gamma = 1.4;
            R = 1.0;
            cv = R / (gamma - 1.0);
            cp = gamma * cv;
        }
    }

    // Pressure from density and temperature: p = rho * R * T
    double pressure(double rho, double T) const {
        return rho * R * T;
    }

    // Temperature from total energy and velocity: T = (E - 0.5*rho*u^2) / (rho*cv)
    // E = rho * cv * T + 0.5 * rho * (u^2 + v^2)
    double temperature(double rho, double E, double u2) const {
        double denom = rho * cv;
        if (denom < 1e-15) return 1.0;  // fallback to reference temperature
        return (E - 0.5 * rho * u2) / denom;
    }

    // Specific internal energy at temperature T: e_int = cv * T
    double internal_energy(double T) const {
        return cv * T;
    }

    // Total energy: E = rho * cv * T + 0.5 * rho * (u^2 + v^2)
    double total_energy(double rho, double u, double v, double T) const {
        return rho * cv * T + 0.5 * rho * (u * u + v * v);
    }

    // Speed of sound: a = sqrt(gamma * R * T)
    double sound_speed(double T) const {
        return std::sqrt(gamma * R * T);
    }

    // Mach number: Ma = |u| / a
    double mach_number(double u, double v, double T) const {
        double a = sound_speed(T);
        if (a < 1e-15) return 0.0;
        return std::sqrt(u * u + v * v) / a;
    }
};
