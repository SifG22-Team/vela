use std::process::ExitCode;
use std::time::Duration;
use vela::motor::{Ajustes, Fin, Modo, Motor, Suceso};
use vela::sistema::{self, Despertador};
use vela::tiempo;

const AYUDA: &str = "\
Mantiene el ordenador despierto.

  vela-cli                      sin límite, hasta que pulses Ctrl+C
  vela-cli 2h                   durante ese tiempo (45, 90m, 1h30, 20s…)
  vela-cli --hasta 23:00        hasta esa hora
  vela-cli --oled …             deja que la pantalla se apague
  vela-cli --con zoom,obs64 …   solo mientras esté abierto alguno de esos programas
  vela-cli --bateria 30 …       se para con esa batería o menos (0: nunca; de serie, 20)
  vela-cli estado               qué ve en este ordenador
";

struct Orden {
    fin: Option<Fin>,
    ajustes: Ajustes,
}

fn leer(argumentos: &[String]) -> Result<Orden, String> {
    let mut ajustes = Ajustes::default();
    let mut fin = None;
    let mut resto = argumentos.iter();
    while let Some(argumento) = resto.next() {
        let mut valor = || resto.next().ok_or(format!("Falta el valor de {argumento}."));
        match argumento.as_str() {
            "--oled" => ajustes.modo = Modo::Oled,
            "--hasta" => {
                let texto = valor()?;
                let hora = tiempo::leer_hora(texto).ok_or(format!("No entiendo la hora «{texto}»."))?;
                let falta = tiempo::falta_para(hora, sistema::ahora_del_dia());
                fin = Some(Fin::Momento(sistema::ahora() + falta));
            }
            "--con" => {
                ajustes.programas = valor()?
                    .to_lowercase()
                    .split(',')
                    .map(|p| p.trim().trim_end_matches(".exe").trim_end_matches(".app").to_string())
                    .filter(|p| !p.is_empty())
                    .collect();
                if ajustes.programas.is_empty() {
                    return Err("Falta decir con qué programas.".into());
                }
            }
            "--bateria" => {
                let texto = valor()?;
                let minima: u8 = texto
                    .parse()
                    .ok()
                    .filter(|m| *m <= 100)
                    .ok_or(format!("La batería va de 0 a 100, no «{texto}»."))?;
                ajustes.bateria_minima = (minima > 0).then_some(minima);
            }
            texto => {
                let dura = tiempo::leer_duracion(texto).ok_or(format!("No entiendo «{texto}»."))?;
                fin = Some(Fin::Momento(sistema::ahora() + dura));
            }
        }
    }
    if !ajustes.programas.is_empty() && fin.is_some() {
        return Err("Elige un tiempo o unos programas, no las dos cosas.".into());
    }
    if ajustes.programas.is_empty() && fin.is_none() {
        fin = Some(Fin::SinLimite);
    }
    Ok(Orden { fin, ajustes })
}

fn estado() {
    let energia = sistema::energia();
    let bateria = match energia.bateria {
        Some(carga) => format!("{carga} %, {}", if energia.enchufado { "enchufado" } else { "sin enchufar" }),
        None => "no hay".into(),
    };
    println!("{:<18}{bateria}", "Batería");
    for (nombre, valor) in sistema::diagnostico() {
        println!("{nombre:<18}{valor}");
    }
}

fn contar(suceso: &Suceso) {
    match suceso {
        Suceso::Terminado => println!("Se acabó el tiempo: ya puede dormirse."),
        Suceso::PausaPorBateria(carga) => println!("En pausa: queda un {carga} % de batería."),
        Suceso::SigueTrasBateria => println!("Sigue despierto."),
        Suceso::EnciendePrograma(nombre) => println!("Despierto mientras esté abierto {nombre}."),
        Suceso::ProgramaCerrado(nombre) => println!("Se cerró {nombre}: ya puede dormirse."),
    }
}

fn mantener(orden: Orden) -> std::io::Result<()> {
    let vigila = !orden.ajustes.programas.is_empty();
    let oled = orden.ajustes.modo == Modo::Oled;
    let mut despertador = Despertador::nuevo("Lo has pedido desde Vela")?;
    let mut motor = Motor::nuevo(orden.ajustes);
    match orden.fin {
        Some(Fin::SinLimite) => println!("Despierto sin límite. Ctrl+C para dejarlo."),
        Some(Fin::Momento(fin)) => {
            let falta = fin.saturating_sub(sistema::ahora());
            let hora = tiempo::escribir_hora(sistema::ahora_del_dia() + falta);
            println!("Despierto hasta las {hora}. Quedan {}.", tiempo::escribir_resto(falta));
        }
        None => println!("Esperando a que se abra: {}.", motor.ajustes.programas.join(", ")),
    }
    if let Some(fin) = orden.fin {
        motor.encender(fin);
    }
    if oled && sistema::corta_con_bateria() && !sistema::energia().enchufado {
        println!("Ojo: con batería, Windows corta este modo a los pocos minutos. Enchúfalo.");
    }
    loop {
        for suceso in motor.paso(&sistema::entorno(vigila)) {
            contar(&suceso);
        }
        despertador.poner(motor.peticion())?;
        if !vigila && !motor.encendido() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(motor.espera(sistema::ahora())));
    }
}

fn main() -> ExitCode {
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    match argumentos.first().map(String::as_str) {
        Some("-h" | "--help" | "--ayuda" | "ayuda") => {
            print!("{AYUDA}");
            return ExitCode::SUCCESS;
        }
        Some("estado") => {
            estado();
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    let orden = match leer(&argumentos) {
        Ok(orden) => orden,
        Err(error) => {
            eprintln!("{error}\n\n{AYUDA}");
            return ExitCode::from(2);
        }
    };
    match mantener(orden) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("El sistema no me deja: {error}");
            ExitCode::FAILURE
        }
    }
}
