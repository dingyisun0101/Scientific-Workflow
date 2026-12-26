// Symplectic Euler in units with mass and stiffness equal to one.
fn step(s: Phase, p: &Dynamics) -> Phase {
    let velocity = s.velocity - p.dt * s.position;
    let position = s.position + p.dt * velocity;
    Phase { position, velocity }
}

#[allow(clippy::unnecessary_cast)] // Only one of the two staged widths needs widening.
fn sample(s: Phase) -> Sample {
    Sample {
        position: s.position as f64,
        energy: 0.5 * (s.position * s.position + s.velocity * s.velocity) as f64,
    }
}
