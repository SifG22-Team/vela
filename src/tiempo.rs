//! Leer y escribir duraciones y horas del día.

pub const MINUTO: u64 = 60;
pub const HORA: u64 = 60 * MINUTO;
pub const DIA: u64 = 24 * HORA;

/// Entiende `45` (minutos), `90m`, `2h`, `1h30`, `1h30m` y `20s`. Devuelve segundos.
pub fn leer_duracion(texto: &str) -> Option<u64> {
    let texto = texto.trim().to_lowercase().replace(' ', "");
    let mut total = 0u64;
    let mut numero = String::new();
    // La unidad de un número suelto: minutos, también detrás de las horas («1h30»).
    let mut ultima = u64::MAX;
    for c in texto.chars() {
        if c.is_ascii_digit() {
            numero.push(c);
            continue;
        }
        let unidad = match c {
            'h' => HORA,
            'm' => MINUTO,
            's' => 1,
            _ => return None,
        };
        if unidad >= ultima {
            return None;
        }
        total = total.checked_add(numero.parse::<u64>().ok()?.checked_mul(unidad)?)?;
        numero.clear();
        ultima = unidad;
    }
    if !numero.is_empty() {
        if ultima <= MINUTO {
            return None;
        }
        total = total.checked_add(numero.parse::<u64>().ok()?.checked_mul(MINUTO)?)?;
    }
    (total > 0).then_some(total)
}

/// Entiende `23:00` y `7:05`. Devuelve los segundos desde medianoche.
pub fn leer_hora(texto: &str) -> Option<u64> {
    let (h, m) = texto.trim().split_once(':')?;
    if h.is_empty() || h.len() > 2 || m.len() != 2 {
        return None;
    }
    if !h.chars().chain(m.chars()).all(|c| c.is_ascii_digit()) {
        return None;
    }
    let (h, m) = (h.parse::<u64>().ok()?, m.parse::<u64>().ok()?);
    (h < 24 && m < 60).then_some(h * HORA + m * MINUTO)
}

/// Cuánto falta para una hora del día. Si ya ha pasado, es la de mañana.
pub fn falta_para(hora: u64, ahora_del_dia: u64) -> u64 {
    if hora > ahora_del_dia {
        hora - ahora_del_dia
    } else {
        hora + DIA - ahora_del_dia
    }
}

/// `1:05` con horas y minutos, `0:42` por debajo de la hora y `9 s` en el último minuto.
pub fn escribir_resto(segundos: u64) -> String {
    if segundos < MINUTO {
        return format!("{segundos} s");
    }
    // Hacia arriba: recién pedidas dos horas se lee 2:00 y no 1:59.
    let minutos = segundos.div_ceil(MINUTO);
    format!("{}:{:02}", minutos / 60, minutos % 60)
}

pub fn escribir_hora(del_dia: u64) -> String {
    let del_dia = del_dia % DIA;
    format!("{:02}:{:02}", del_dia / HORA, del_dia % HORA / MINUTO)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn duraciones() {
        for (texto, esperado) in [
            ("45", 45 * MINUTO),
            ("90m", 90 * MINUTO),
            ("2h", 2 * HORA),
            ("1h30", 90 * MINUTO),
            ("1h 30m", 90 * MINUTO),
            ("1H5m10s", HORA + 5 * MINUTO + 10),
            ("20s", 20),
        ] {
            assert_eq!(leer_duracion(texto), Some(esperado), "{texto}");
        }
        for texto in
            ["", "0", "0h", "h", "-5", "2x", "30m1h", "1h1h", "30m5", "99999999999999999999", "99999999999999999h"]
        {
            assert_eq!(leer_duracion(texto), None, "{texto}");
        }
    }

    #[test]
    fn horas() {
        assert_eq!(leer_hora("23:00"), Some(23 * HORA));
        assert_eq!(leer_hora("7:05"), Some(7 * HORA + 5 * MINUTO));
        for texto in ["24:00", "12:60", "12", "12:5", ":30", "+1:30", "a:bc"] {
            assert_eq!(leer_hora(texto), None, "{texto}");
        }
    }

    #[test]
    fn la_hora_pasada_es_la_de_manana() {
        assert_eq!(falta_para(23 * HORA, 22 * HORA), HORA);
        assert_eq!(falta_para(HORA, 23 * HORA), 2 * HORA);
        assert_eq!(falta_para(HORA, HORA), DIA);
    }

    #[test]
    fn el_resto_se_lee_bien() {
        assert_eq!(escribir_resto(2 * HORA), "2:00");
        assert_eq!(escribir_resto(2 * HORA - 1), "2:00");
        assert_eq!(escribir_resto(42 * MINUTO), "0:42");
        assert_eq!(escribir_resto(9), "9 s");
        assert_eq!(escribir_hora(DIA + 65 * MINUTO), "01:05");
    }
}
