//! Ecuaciones LaTeX como lista de trazos con posiciones ya calculadas.

pub use ratex_types::color::Color;
pub use ratex_types::display_item::{DisplayItem, DisplayList};
pub use ratex_types::path_command::PathCommand;

/// Coloca `latex`. Las medidas van en «em»: se multiplican por el tamaño de
/// letra en píxeles, así que una misma lista sirve para cualquier zoom.
pub fn coloca(latex: &str) -> Result<DisplayList, String> {
    let nodos = ratex_parser::parse(latex).map_err(|e| e.to_string())?;
    let caja = ratex_layout::layout(&nodos, &ratex_layout::LayoutOptions::default());
    ratex_layout::validate_layout(&caja)?;
    Ok(ratex_layout::to_display_list(&caja))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Lo que hará falta en las primeras lecciones.
    const MUESTRAS: &[(&str, &str)] = &[
        ("derivada por definición", r"f'(x) = \lim_{h \to 0} \frac{f(x+h) - f(x)}{h}"),
        ("teorema fundamental", r"\int_a^b f(x)\,dx = F(b) - F(a)"),
        ("cuadrática", r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}"),
        ("suma de Riemann", r"\sum_{i=1}^{n} f(x_i^*)\,\Delta x"),
        ("gaussiana", r"\int_{-\infty}^{\infty} e^{-x^2}\,dx = \sqrt{\pi}"),
        ("serie de Taylor", r"f(x) = \sum_{n=0}^{\infty} \frac{f^{(n)}(a)}{n!}(x-a)^n"),
        ("derivada parcial", r"\frac{\partial^2 u}{\partial t^2} = c^2 \nabla^2 u"),
        ("integral de línea", r"\oint_C \vec{F} \cdot d\vec{r} = \iint_S (\nabla \times \vec{F}) \cdot d\vec{S}"),
        ("matriz", r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}"),
        ("a trozos", r"|x| = \begin{cases} x & x \ge 0 \\ -x & x < 0 \end{cases}"),
        ("pasos alineados", r"\begin{aligned} 2x + 3 &= 7 \\ x &= 2 \end{aligned}"),
        ("segunda ley", r"\vec{F} = m\vec{a}"),
        ("Maxwell", r"\nabla \cdot \mathbf{E} = \frac{\rho}{\varepsilon_0}"),
        ("Schrödinger", r"i\hbar\frac{\partial}{\partial t}\Psi = \hat{H}\Psi"),
        ("relatividad", r"E = \gamma m c^2,\quad \gamma = \frac{1}{\sqrt{1 - \frac{v^2}{c^2}}}"),
        ("conjuntos", r"\forall \varepsilon > 0\ \exists \delta > 0 : x \in \mathbb{R}"),
        ("texto", r"v = \frac{d}{t} \quad \text{velocidad media}"),
        ("tachado", r"\frac{\cancel{x}(x+1)}{\cancel{x}} = x + 1"),
        ("llave", r"\underbrace{1 + 1 + \cdots + 1}_{n}"),
        ("color", r"\textcolor{red}{a} + b"),
        ("acentos", r"\text{función pequeña: área, según ángulo}"),
    ];

    #[test]
    fn las_formulas_de_las_lecciones_se_colocan() {
        let mut fallos = Vec::new();
        for (nombre, tex) in MUESTRAS {
            match coloca(tex) {
                Ok(l) if l.items.is_empty() || !(l.width > 0.0) || !(l.total_height() > 0.0) => fallos.push(format!("{nombre}: vacía")),
                Ok(l) => {
                    // Nada se sale mucho de la caja que declara.
                    for i in &l.items {
                        if let DisplayItem::GlyphPath { x, y, .. } = i {
                            if *x < -0.5 || *x > l.width + 0.5 || *y < -0.5 || *y > l.total_height() + 0.5 {
                                fallos.push(format!("{nombre}: letra en ({x:.2}, {y:.2}) fuera de {:.2}×{:.2}", l.width, l.total_height()));
                            }
                        }
                    }
                }
                Err(e) => fallos.push(format!("{nombre}: {e}")),
            }
        }
        assert!(fallos.is_empty(), "{fallos:#?}");
    }

    #[test]
    fn latex_incorrecto_es_error_no_panico() {
        for t in [r"\frac{1}", r"\noexiste{x}", r"\begin{pmatrix} a", "{", r"\left( x"] {
            assert!(coloca(t).is_err(), "«{t}» debería fallar");
        }
    }

    #[test]
    fn colocar_es_rapido() {
        let t = std::time::Instant::now();
        for _ in 0..20 {
            for (_, tex) in MUESTRAS {
                coloca(tex).unwrap();
            }
        }
        let por = t.elapsed().as_secs_f64() * 1000.0 / (20 * MUESTRAS.len()) as f64;
        println!("colocar una fórmula: {por:.3} ms");
        assert!(por < 8.0, "{por:.2} ms");
    }
}
