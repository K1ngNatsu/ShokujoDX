---
id: arranging
title: Organizar y el orden de bordado
group: design
keywords: organizar, girar, rotar, reflejar, voltear, sesgar, inclinar, puntos de referencia, centrar, alinear, espaciar por igual, distribuir, mismo tamaño, copias, disposición, copiar otra vez, copiar al arrastrar, línea de referencia, espejo combinado, matriz, filas, óvalo, corona, caleidoscopio, reflejar, agrupar, desagrupar, bloquear, desbloquear, orden de bordado, secuencia, cambios de color, orden más corto, orden para gorras, unión más cercana, orden de clic, bordar más rápido, unir hilos, detalles pequeños, distancia de corte, huecos, unir al dibujar
---
# Organizar y el orden de bordado

La pestaña **Organizar** mueve y copia objetos, y define el orden en el
que se bordan.

## Transformar

- **Girar 90° a la izquierda**, **Girar 90° a la derecha** ([Ctrl+R](key:RotateCw)) y
  **Girar 180°** giran la selección.
- **Espejo izquierda-derecha** (H) y **Espejo arriba-abajo** (V) la
  reflejan.
- **Centrar en el bastidor** mueve la selección al centro del bastidor.
- **Línea de espejo**: haga clic en dos puntos de una línea; la selección
  se refleja respecto a ella. Mantenga **Ctrl** para conservar el
  original.
- **Puntos de referencia**: haga clic en dos puntos de la selección, y
  después en los lugares adonde van. La selección se mueve, gira y escala
  para encajar.
- **Línea de referencia**: haga clic en los dos extremos de una línea de la
  selección, y después escriba la longitud y el ángulo que debe tener la
  línea. El primer extremo no se mueve. Con **Escalar los objetos a la
  longitud** desactivado, los objetos solo giran.
- **Girar** gira la selección el ángulo del campo de al lado (en sentido
  horario). **Sesgar** la inclina con los ángulos X e Y.

Para girar todo el diseño en el bastidor, use **Bastidor > Girar diseño**.

## Alinear, espaciar y tamaño

Seleccione dos o más objetos. El primer objeto seleccionado es el que
siguen los demás.

- **Alinear**: bordes **Izquierda**, **Centro**, **Derecha**, **Arriba**,
  **Medio** y **Abajo**.
- **Espacio y tamaño**: **A través** y **Abajo** espacian por igual tres o
  más objetos. **Mismo ancho**, **Misma altura** y **Mismo tamaño** dan a
  la selección el tamaño del primer objeto seleccionado.

## Copias

- **Copiar al arrastrar**: mantenga **Ctrl** o **Alt** mientras arrastra
  objetos, o su control de giro. Los objetos se quedan, y una copia va con el
  puntero. En una pantalla táctil, active **Organizar > Copiar al arrastrar**.
- **Copiar otra vez** ([Ctrl+Mayús+D](key:CopyAgain)) hace la última copia una
  vez más, a la misma distancia y giro. Mover, girar o escalar la copia
  también cuenta. Para una fila de diez copias, arrastre
  una copia y pulse las teclas nueve veces.
- **Disposiciones** abre una ventana que crea copias de la selección. El
  lienzo muestra las copias mientras cambia los valores, y **Crear copias**
  las crea.
  - **Espejo**: una copia reflejada a la derecha, abajo, o ambas, con un
    espacio.
  - **Filas y columnas**: filas y columnas de copias. La distancia cuenta entre los
    bordes, o de centro a centro. Una fila de cada dos puede empezar más a la
    derecha (**Mitad** hace ladrillos) y puede estar reflejada.
  - **Corona**: copias alrededor de un centro debajo de la selección, a un
    radio. Con **Óvalo**, el radio a lo ancho es otro. **Las copias quedan
    derechas** hace que las copias no giren.
  - **Caleidoscopio**: una corona con una copia reflejada en cada parte.
  - **Unir las copias que se tocan**: los rellenos que se superponen se
    vuelven un relleno, y las líneas y columnas cuyos extremos se tocan se
    vuelven una.
- **Espejo a la derecha**, **Espejo abajo** y **Espejo en ambos** añaden
  copias reflejadas al momento.
- **Reflejar**: haga clic en dos puntos de una línea; se añade una copia
  reflejada de la selección.

![La corona](wreath)

## Agrupar y bloquear

- **Agrupar**: un clic en un objeto selecciona todo el grupo. Un doble
  clic en un objeto de un grupo selecciona solo ese objeto, por ejemplo
  para cambiar su tipo de puntada; un clic en un objeto fuera del grupo
  vuelve a seleccionar grupos enteros. Cuando hay un grupo seleccionado, el
  panel Propiedades también tiene un botón para cada objeto del grupo.
  **Desagrupar** saca la selección de sus grupos.
- **Bloquear**: los objetos bloqueados no se pueden seleccionar ni
  cambiar. **Desbloquear todo** los desbloquea.

## El orden de bordado

El panel **Secuencia** muestra los objetos en el orden en que se bordan.
Un objeto que se borda después queda encima. Arrastre objetos en el
panel, o use los botones de su parte superior. Cerca del borde superior
o inferior del panel, la lista se desplaza durante el arrastre.

- Haga doble clic en el número de un objeto, escriba su nueva posición
  en el orden de bordado (por ejemplo 1 para bordarlo primero) y pulse
  **Intro**. **Esc** conserva la posición anterior.
- **Filas compactas** (un botón de la fila de arriba del panel) muestra una
  línea para cada objeto, con una imagen pequeña. Ayuda en una lista larga.

- **Al inicio**, **Atrás uno**, **Adelante uno** y **Al final** mueven la
  selección en el orden.
- **Atrás un color** y **Adelante un color** la mueven más allá de los
  objetos de un color.
- **Por orden de clic**: haga Ctrl+clic en los objetos en el orden que
  quiere, y después haga clic aquí.

![Los puntos en el orden más corto](sew-order-after)

## Menos cambios de color y cortes

Cada cambio de color detiene la máquina (o cambia la aguja), y cada corte
cuesta tiempo.

- **Menos cambios de color** une bloques de un color donde ningún objeto
  superpuesto estorba. Lo que está encima sigue encima. El panel Secuencia
  tiene el mismo comando en su menú **Mejorar** (la varita mágica), con el
  número de cambios de color que quita.
- **Agrupar por color**: el mínimo de cambios de color. Puede poner un
  objeto debajo de otro que lo cubría, así que compruebe el diseño
  después.
- **Orden más corto** borda primero los objetos más cercanos de cada
  color, para que la aguja no vaya de un lado a otro: menos
  desplazamientos y menos cortes. Los colores y lo que está encima no
  cambian. Un mensaje junto al lienzo dice cuántos cortes y cuánto
  desplazamiento ahorró.
- **Unión más cercana**: cada objeto termina en el punto más cercano al
  siguiente, que empieza allí. Así los huecos cortos reciben puntadas de
  desplazamiento, no cortes. Con **Unir al dibujar** activado, cada objeto que
  dibuje se une así al objeto anterior, si los dos tienen el mismo hilo.
- **Bordar más rápido** hace cuatro cosas en una ventana, cada una activada
  o no: **Unir hilos parecidos** (los hilos cuyos colores difieren en el
  valor o menos pasan a ser el hilo que borda más), **Quitar detalles
  pequeños** (rellenos, columnas de satén y líneas más pequeños que el
  tamaño, no en grupos), **Coser sobre huecos de hasta** (un hueco hasta la
  siguiente parte del mismo color de hasta esta longitud recibe una puntada
  de desplazamiento, no un corte; el diseño guarda este valor, y si está
  desactivado decide la máquina) y **Menos cambios de color**. Una tabla
  muestra los hilos, cambios de color, cortes, puntadas, el tiempo de
  bordado y el desplazamiento visible, antes y después, y el lienzo marca el
  desplazamiento visible. **Estándar** pone los valores de la primera
  apertura. **Quitar detalles pequeños** también deja los objetos bloqueados
  y los objetos de contornos, formas enlazadas, ojales, aplicaciones y
  bocetos. **Usar este orden** guarda el resultado como un paso que puede
  deshacer; **Cancelar** vuelve atrás.

## Gorras

Una gorra se mueve en su marco cuando las puntadas tiran de ella. **Orden
para gorras** borda los objetos de cada color desde el centro hacia fuera
y de abajo arriba, y las letras desde la letra central hacia fuera, para
que la tela de la gorra no se mueva. Con un marco de gorras como bastidor,
la información del diseño avisa cuando el orden no es así.

## Los puntos de inicio y de fin

Las puntadas de un relleno o de un satén dependen de dónde está la aguja
cuando empieza el objeto, así que un cambio del orden de bordado puede
cambiarlas un poco. Remodelar muestra el inicio (verde) y el final (rojo)
del objeto seleccionado; arrástrelos para cambiar dónde empieza y
termina. **Bastidor > Opciones de bastidor > Inicio y fin automáticos**
define adónde va la aguja antes de la primera puntada y después de la
última.
