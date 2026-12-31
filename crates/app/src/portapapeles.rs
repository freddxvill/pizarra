//! Deja una imagen PNG en el portapapeles, para pegarla en otro programa.

use gpui::App;

#[cfg(not(target_os = "linux"))]
pub fn pon(png: Vec<u8>, cx: &App) -> Result<(), String> {
    cx.write_to_clipboard(gpui::ClipboardItem::new_image(&gpui::Image::from_bytes(gpui::ImageFormat::Png, png)));
    Ok(())
}

/// GPUI 0.3 solo publica texto en X11: se guarda la imagen para sí y a los demás
/// les llega un texto vacío. Por eso se publica aquí.
#[cfg(target_os = "linux")]
pub fn pon(png: Vec<u8>, _: &App) -> Result<(), String> {
    x11::publica(png).map_err(|e| format!("No se pudo copiar la imagen: {e}"))
}

#[cfg(target_os = "linux")]
mod x11 {
    use std::error::Error;

    use x11rb::connection::{Connection, RequestConnection};
    use x11rb::protocol::Event;
    use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt, CreateWindowAux, EventMask, PropMode, SELECTION_NOTIFY_EVENT, SelectionNotifyEvent, WindowClass};
    use x11rb::rust_connection::RustConnection;
    use x11rb::wrapper::ConnectionExt as _;
    use x11rb::{COPY_DEPTH_FROM_PARENT, COPY_FROM_PARENT, CURRENT_TIME, NONE};

    /// En X11 no hay un sitio donde dejar lo copiado: quien copia se declara dueño
    /// del portapapeles y contesta a cada programa que quiera pegar.
    pub fn publica(png: Vec<u8>) -> Result<(), Box<dyn Error>> {
        let (con, pantalla) = x11rb::connect(None)?;
        // La respuesta va entera en un mensaje; suelen caber 16 MB.
        if png.len() + 64 > con.maximum_request_bytes() {
            return Err("es demasiado grande; guárdala como PNG".into());
        }
        let ventana = con.generate_id()?;
        let raiz = con.setup().roots[pantalla].root;
        con.create_window(COPY_DEPTH_FROM_PARENT, ventana, raiz, 0, 0, 1, 1, 0, WindowClass::INPUT_OUTPUT, COPY_FROM_PARENT, &CreateWindowAux::new())?;
        let atomo = |n: &str| -> Result<Atom, Box<dyn Error>> { Ok(con.intern_atom(false, n.as_bytes())?.reply()?.atom) };
        let (portapapeles, tipos, mime) = (atomo("CLIPBOARD")?, atomo("TARGETS")?, atomo("image/png")?);
        con.set_selection_owner(ventana, portapapeles, CURRENT_TIME)?;
        if con.get_selection_owner(portapapeles)?.reply()?.owner != ventana {
            return Err("otro programa está usando el portapapeles".into());
        }
        std::thread::spawn(move || atiende(&con, tipos, mime, &png));
        Ok(())
    }

    /// Hasta que alguien copie otra cosa.
    fn atiende(con: &RustConnection, tipos: Atom, mime: Atom, png: &[u8]) -> Result<(), Box<dyn Error + Send + Sync>> {
        loop {
            match con.wait_for_event()? {
                Event::SelectionClear(_) => return Ok(()),
                Event::SelectionRequest(p) => {
                    // Los programas muy antiguos no dicen en qué propiedad lo quieren.
                    let en = if p.property == NONE { p.target } else { p.property };
                    let mut property = en;
                    if p.target == tipos {
                        con.change_property32(PropMode::REPLACE, p.requestor, en, AtomEnum::ATOM, &[tipos, mime])?;
                    } else if p.target == mime {
                        con.change_property8(PropMode::REPLACE, p.requestor, en, mime, png)?;
                    } else {
                        property = NONE;
                    }
                    let hecho = SelectionNotifyEvent { response_type: SELECTION_NOTIFY_EVENT, sequence: 0, time: p.time, requestor: p.requestor, selection: p.selection, target: p.target, property };
                    con.send_event(false, p.requestor, EventMask::NO_EVENT, hecho)?;
                    con.flush()?;
                }
                _ => {}
            }
        }
    }
}
