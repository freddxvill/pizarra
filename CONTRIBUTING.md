# Colaborar en Pizarra

Gracias por querer ayudar. Valen los errores, las ideas y el código.

## Avisar de un error o proponer algo

Abre una [incidencia](https://github.com/freddxvill/pizarra/issues). Si es un error, di qué sistema usas, qué
hiciste y qué esperabas; una captura ayuda mucho. Antes de un cambio grande, coméntalo ahí: así no trabajas
en algo que no encaja.

## Cambiar el código

1. Haz una copia (*fork*) y una rama para tu cambio.
2. Compila y pruébalo:

   ```sh
   cargo run --release -p pizarra
   cargo test --release -p nucleo -p pizarra
   ```

3. Abre un *pull request* que diga qué cambia y por qué. GitHub lo compila, lo prueba y hace los
   instaladores en Linux, Windows y macOS. Los tres tienen que salir bien; los instaladores quedan en la
   ejecución, para probar tu cambio sin compilar.

Al proponer un cambio, aceptas que se publique con la [licencia MIT](LICENSE) del proyecto.

## Cómo está hecho

| Carpeta | Qué hay |
|---|---|
| `crates/nucleo` | Lo que no necesita ventana: funciones, ecuaciones, documento, orden y peticiones |
| `crates/app` | La ventana, el dibujo, el canal con los agentes y el servidor MCP |
| `crates/consola` | La orden `pizarra` de Windows |
| `herramientas` | Pruebas de ventana y clases de ejemplo |
| `paquetes` | Los instaladores |

- El código, los comentarios y la interfaz están en español.
- Los cálculos van en `nucleo`, con su prueba al lado, y la ventana solo dibuja.
- Una dependencia nueva tiene que valer la pena: Pizarra quiere seguir siendo ligera.
- Si cambias lo que puede hacer un agente, cambia también [guia.md](crates/app/src/guia.md), que es lo que
  lee para dar clase, y prueba que lo entiende.

## Pruebas de ventana

En Linux con X11 se puede probar la app entera, con clics y teclas simulados. Abre varias ventanas en tu
pantalla durante un minuto y usa carpetas temporales: no toca tus pizarras ni tus agentes.

```sh
cargo build --release -p pizarra
herramientas/pruebas.sh target/release/pizarra /tmp/pizarra-capturas
```

`herramientas/humo.sh` es la prueba corta que GitHub pasa en los tres sistemas.

## Publicar una versión

Se cambia la versión en `Cargo.toml`, se cuentan las novedades en [CHANGELOG.md](CHANGELOG.md) y, con todo en
`main`, se pone una etiqueta. GitHub compila los tres sistemas y, si todo sale bien, publica los instaladores
en Releases:

```sh
git tag -a v1.0.0 -m "Pizarra 1.0.0"
git push origin v1.0.0
```

Con la versión ya publicada, se actualizan los enlaces y los pesos (los que muestra GitHub) de la tabla de descargas del
[README](README.md).
