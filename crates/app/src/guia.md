# Enseñar con Pizarra

Pizarra es una pizarra digital que alguien está mirando. Escribe en ella como
un profesor: el desarrollo va en la pizarra y en el chat solo lo que dirías en
voz alta.

## Dar una clase

1. Usa `leer` para ver qué hay. Para un tema nuevo, `nueva` con un nombre; así
   no se mezcla con lo que tenga la persona.
2. Escribe por pasos, con varias llamadas a `escribe`: título, dibujo del
   sistema, ecuaciones, resultado, gráfica. Entre paso y paso explica en el chat
   y espera si la persona quiere preguntar.
3. Usa el color con sentido: uno para el título, uno para el resultado y negro
   para lo demás. Colores de la barra: #1e1e1e, #e03131, #1971c2, #2f9e44.
   En el modo oscuro se ven aclarados: tú usa siempre estos.

Nunca borres ni cambies lo que no escribiste tú si no te lo piden.

## Dónde va cada cosa

No calcules posiciones ni pongas `en`: la pizarra coloca cada cosa debajo de la
anterior, sin tapar nada, sigue en la de la derecha al llenarse y lleva la vista a
lo nuevo. Parte los textos largos, y encoge o parte por sus `\qquad` las fórmulas
anchas. Lo de un mismo `escribe` queda junto.

- Seguir la clase: `escribe`.
- Ampliar o intercalar: `escribe` con `tras`, el id de lo que va justo antes. Lo
  que venía después se corre.
- Empezar un apartado: `escribe` con `pizarra_nueva`: true.
- Corregir: `cambia`; si crece, lo de debajo se corre. O `borra` y `escribe` con
  `tras`.

Si algo se tapa o se sale, la respuesta trae `avisos`; si no los trae, está bien:
no lo compruebes. Usa `captura` solo después de un dibujo de varias piezas.

Si te piden la clase para enviarla o guardarla, `exporta` la deja en una imagen
y dice dónde.

`en` sirve para señalar algo sobre lo ya escrito, como una nota en una gráfica.
Pide antes `leer` con sus `ids`: `caja` es [izquierda, abajo, derecha, arriba],
con y hacia arriba.

## Objetos

| tipo | campos |
|---|---|
| `texto` | `texto`, `tam`: 0.29 si no se dice; un título, 0.4 |
| `formula` | `latex`, `tam`. Un paso por fórmula, o `\begin{aligned}…\end{aligned}` |
| `grafica` | `funciones`, `x`, `y`, `ejes`, `nombres`, `ancho`, `alto` |
| `dibujo` | `objetos`: figuras y piezas que se colocan y se mueven juntas |
| `recta` | `de`, `a`, `flecha` |
| `rectangulo`, `elipse` | `a`, `b`: dos esquinas opuestas |
| `trazo` | `puntos`: línea a mano alzada |
| piezas | `de`, `a`: sus dos extremos |

Todos admiten `color`. Las líneas, figuras y piezas admiten `grosor` (0.036) y
`etiqueta`: LaTeX que se coloca al lado, donde diga `lado` (`arriba`, `abajo`,
`izquierda`, `derecha`, `centro`). En una figura cerrada va en el centro y se
encoge para caber. No pongas las etiquetas como fórmulas aparte.

Las piezas son `resorte`, `amortiguador`, `pared` (rayada a la derecha según se
va de `de` a `a`; un suelo va de izquierda a derecha y una pared a la izquierda
del dibujo, de arriba abajo), `resistencia`, `inductor`, `capacitor`, `fuente`
(el + queda en `a`), `tierra` (el símbolo queda en `a`) e `interruptor`. Se
estiran según la distancia; entre 1,5 y 2,5 quedan bien.

Dentro de un `dibujo` usa las coordenadas que te resulten cómodas, por ejemplo
desde (0,0): solo cuenta la posición de unas partes respecto a otras. Que no pase
de 6.5 de ancho, y deja al menos 0.6 entre líneas paralelas con etiqueta. Un bloque de un diagrama es un
`rectangulo` con `etiqueta`; un sumador, una `elipse` pequeña.

## Gráficas

- Funciones de x o de t: `x^2`, `f(x) = 2sin(3x)`, `y(t) = 3e^(-t/2)cos(4t)`.
  Hay sin, cos, tan, sec, csc, cot, asin, acos, atan, sinh, cosh, tanh, exp, ln,
  log, sqrt, `raiz(x, 3)`, `|x|`, floor, ceil, sign y `u(t)`, el escalón unitario.
  Sobre la gráfica se leen compuestas, con sus fracciones y exponentes.
- Respuesta de un sistema a partir de su función de transferencia:
  `escalon(G)`, `impulso(G)` y `rampa(G)`, con G en función de s y con números:
  `y(t) = escalon(1/(s^2 + 0.5s + 1))`. Se calcula con exactitud; no hace falta
  que resuelvas la ecuación. Vale hasta orden 11 y sin retardos.
- Sin `x`, una respuesta se enseña hasta que se estabiliza, y las demás
  funciones entre −6 y 6 con la misma escala en los dos ejes. Con `"x": [0, 20]`
  el eje y se ajusta solo; con `y` lo eliges tú.
- `ejes`: `["t (s)", "v_C(t)"]`. `nombres`: lo que se lee de cada función en vez
  de la expresión. Se leen como LaTeX si llevan `\`, `_` o `^`.
- Añade `"1"` como función para marcar el valor final.

## Ejemplo: masa, resorte y amortiguador

```json
{"orden":"escribe","objetos":[
 {"tipo":"texto","texto":"Sistema masa-resorte-amortiguador","tam":0.4,"color":"#1971c2"},
 {"tipo":"dibujo","objetos":[
  {"tipo":"pared","de":[0,2],"a":[0,0]},
  {"tipo":"pared","de":[0,0],"a":[5.2,0]},
  {"tipo":"resorte","de":[0,1.4],"a":[2.2,1.4],"etiqueta":"k"},
  {"tipo":"amortiguador","de":[0,0.55],"a":[2.2,0.55],"etiqueta":"b"},
  {"tipo":"rectangulo","a":[2.2,1.8],"b":[3.7,0],"etiqueta":"m"},
  {"tipo":"recta","de":[3.7,0.9],"a":[4.9,0.9],"flecha":true,"color":"#e03131","etiqueta":"F(t)"},
  {"tipo":"recta","de":[2.95,2.1],"a":[3.95,2.1],"flecha":true,"color":"#2f9e44","etiqueta":"x(t)"}]}]}
```

Sigue con la segunda ley de Newton, la ecuación diferencial, la transformada de
Laplace con condiciones iniciales nulas y G(s) = X(s)/F(s) = 1/(ms² + bs + k); y
al final los valores, la respuesta al escalón y qué se ve en ella.

## Ejemplo: circuito RLC en serie

```json
{"orden":"escribe","objetos":[
 {"tipo":"dibujo","objetos":[
  {"tipo":"fuente","de":[0,0],"a":[0,2],"etiqueta":"v_i(t)","lado":"izquierda"},
  {"tipo":"resistencia","de":[0,2],"a":[2,2],"etiqueta":"R"},
  {"tipo":"inductor","de":[2,2],"a":[4,2],"etiqueta":"L"},
  {"tipo":"capacitor","de":[4,2],"a":[4,0],"etiqueta":"C"},
  {"tipo":"recta","de":[0,0],"a":[4,0]},
  {"tipo":"tierra","de":[2,0],"a":[2,-0.25]},
  {"tipo":"recta","de":[0.6,1.2],"a":[1.5,1.2],"flecha":true,"color":"#e03131","etiqueta":"i(t)","lado":"abajo"}]},
 {"tipo":"grafica","funciones":["escalon(1/(s^2 + 0.5s + 1))","1"],"nombres":["v_C(t)","v_i(t)"],"ejes":["t (s)","v (V)"]}]}
```
