---
id: hooping
title: Diseños más grandes que el bastidor
group: production
keywords: grande, varios bastidores, multibastidor, dividir, línea de división, bastidores, colocaciones, distribución automática, marcas de registro, superposición, unión, vista previa de colocaciones, producir colocaciones, hoja de colocaciones, bastidor de varias posiciones, volver a enmarcar, borde, acolchado
---
# Diseños más grandes que el bastidor

Un diseño más grande que el bastidor se borda en partes. Cada parte es una
**colocación en bastidor**: la borda, mueve la tela en el bastidor y borda
la parte siguiente. El panel **Bastidor > Bastidores** crea las
colocaciones. Vea [Tutorial: un diseño en dos
colocaciones](tutorial-hooping).

## Modo de bastidores

**Bastidor > Modo de bastidores** muestra las colocaciones en el lienzo,
cada una con su número y su color. En el modo de bastidores:

- Arrastre el campo de una colocación para moverla.
- Arrastre una línea de división o sus nodos para cambiarla.
- Haga clic en una colocación o una línea de división para seleccionarla;
  **Supr** la quita.
- **Esc** termina el modo de bastidores.

## Crear las colocaciones

- **Distribución automática** crea el menor número de colocaciones del
  bastidor que cubren el diseño, con líneas de división entre ellas. Un
  bastidor de varias posiciones recibe una colocación para cada una de sus
  posiciones. En una posición con **Media vuelta**, el bastidor va en la
  máquina girado media vuelta: el lienzo muestra 180° junto al número de la
  colocación, y su archivo de máquina también está girado.
- **Añadir colocación en bastidor** añade una colocación en el centro del
  lienzo. **Girar colocación** gira 90° la colocación seleccionada (el
  bastidor va sobre la tela en el otro sentido). **Eliminar** elimina la
  colocación o la línea de división seleccionada.
- **Línea de división** dibuja una línea de división: haga clic en sus
  puntos, y luego **Intro** o un doble clic. Un objeto que no cabe en una
  colocación se corta en la línea de división.
- **Quitar líneas de división** quita todas las líneas de división; así
  cada zona va a una sola colocación. **Quitar colocaciones** quita todas
  las colocaciones.

Un objeto que cabe en la colocación donde está su mayor parte queda entero.
Una columna de satén, las letras, el punto de cruz y las puntadas de un
archivo de máquina también van enteros a otra colocación si caben en ella.
Un relleno, una aplicación, un objeto vectorial y una línea no: se cortan
en la línea de división. Un objeto también se corta, o va a otra
colocación, si taparía un objeto que debe quedar encima. Si el orden no
puede ser correcto, un aviso nombra los dos objetos. El programa corta de
modo que la unión no se vea:

- **Relleno**: en la línea de división; las dos partes se superponen un
  poco.
- **Satén**: a través de la columna, entre dos puntadas; las dos partes se
  superponen un poco.
- **Letras**: entre dos letras. Solo se corta una letra más grande que el
  bastidor, en sus columnas y rellenos.
- **Punto de cruz**: a lo largo de su cuadrícula.
- **Puntadas** de un archivo de máquina: en un punto de aguja, con puntadas
  de remate.

Ponga las líneas de división donde un corte no se ve, por ejemplo entre dos
objetos, o a través de un relleno o una columna y no a lo largo de ellos.

![La ventana Vista previa de colocaciones](hooping-preview)

## Opciones

El panel **Bastidor > Opciones de bastidores** tiene:

- **Bastidor**: el bastidor de las colocaciones.
- **Margen**: el espacio entre el borde del campo y las puntadas.
- **Superposición de campos**: cuánto se superponen como mínimo los campos
  de dos colocaciones (para la distribución automática). Allí van las
  marcas de registro.
- **Superposición de unión**: cuánto entra un relleno cortado o una
  columna de satén cortada en la colocación siguiente, para que no se vea
  la tela en la unión. Allí hay más hilo: no la haga mayor de lo que
  necesita el error de su colocación.
- **Marcas de registro**: cruces donde se juntan dos colocaciones. La
  primera colocación las borda al final, la siguiente al principio. Ponga
  las marcas de la colocación nueva sobre las marcas que bordó, y luego
  borde.

## Comprobar y escribir los archivos

- **Vista previa de colocaciones** muestra una imagen de cada colocación
  con sus puntadas, colores y advertencias. Las colocaciones se bordan en
  el orden de sus números.
- **Producir colocaciones** escribe un archivo de máquina para cada
  colocación (nombre_1, nombre_2, …), con los archivos de Producir diseño,
  y una hoja de colocaciones (PDF) con el orden y los lugares. Los nombres
  tienen el texto, el número de pedido y el número correlativo que usted
  configura en Producir diseño.

## Cómo bordar las colocaciones

1. Marque las líneas de centro del diseño en la tela, o use la plantilla
   del bastidor (Bastidor > Plantilla del bastidor).
2. Enmarque la tela para la colocación 1 y borde su archivo.
3. Mueva la tela en el bastidor al lugar de la colocación 2. La hoja de
   colocaciones muestra dónde va.
4. En la máquina, mueva el diseño para que sus primeras marcas de registro
   estén sobre las marcas que bordó la colocación 1.
5. Borde la colocación 2, y así sucesivamente.

Los bloques de acolchado más grandes que el bastidor también se bordan en
colocaciones: vea [Acolchado](quilting).
