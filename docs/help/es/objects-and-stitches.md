---
id: objects-and-stitches
title: Objetos y puntadas
group: design
keywords: objeto, puntada, recta, satén, relleno, tatami, aplique, letras, vector, objeto de puntadas, densidad, espaciado, base, ligera, fuerte, doble, compensación de tiro, longitud de puntada, dividir, puntadas cortas, líquido, omitir la última puntada, efectos, acordeón, puntada a mano, cordón, esquinas, inglete, salto automático, espaciado automático, borde dentado, trapunto, propiedades, posición, tamaño
---
# Objetos y puntadas

Un diseño es una lista de objetos. El programa crea las puntadas de cada
objeto a partir de su forma y sus ajustes. Cuando cambia la forma o un
ajuste, las puntadas cambian al momento.

## Tipos de objetos

- **Líneas**: puntadas rectas a lo largo de una línea (sencilla, triple, o
  una columna de un tipo de puntada a lo largo de la línea).
- **Columnas**: puntadas de satén a través de una columna, de un lado al
  otro. Buenas para bordes y letras de hasta unos 10 mm de ancho.
- **Rellenos**: filas de puntadas que cubren un área (tatami y otros tipos
  de relleno).
- **Aplique**: una línea de colocación, una parada, una fijación, una
  parada y un satén de cubierta. Un objeto de aplique con más piezas puede
  tener hasta cuatro capas de tela (Propiedades del objeto > Capas): cada
  capa se borda por turno, y las cubiertas van al final. Vea [Tutorial: un
  aplique](tutorial-applique).
- **Letras**: texto en una fuente. Cada letra tiene partes de satén y de
  relleno. Vea [Letras y monogramas](lettering).
- **Vectores**: gráficos sin puntadas. **Convertir** crea bordado a partir
  de ellos. Vea [Gráficos vectoriales y formas](artwork).
- **Objetos de puntadas**: puntadas de un archivo de máquina o de una
  puntada fotográfica. El programa las borda tal cual. Remodelar mueve,
  añade y borra puntos de aguja sueltos. **Reconocer objetos** (Arte >
  Convertir) los convierte en objetos de puntada recta, columnas de satén
  y rellenos que puede escalar y editar; **Reconocer contornos** los
  convierte en rellenos.
- **Punto de cruz** y **strass**: vea [Decoración especial](specialty).

## Propiedades del objeto

Seleccione un objeto para ver sus ajustes en el panel **Propiedades del
objeto**. Cada ajuste tiene al lado una palabra que dice qué significa el
valor, por ejemplo «denso» o «largo». Ponga el puntero sobre el nombre de
un ajuste para ver qué hace.

Seleccione más objetos para cambiarlos todos. **Ajustes de puntada**
muestra los ajustes del primer objeto de un tipo (puntadas rectas,
columnas de satén, rellenos, apliques o letras), y un cambio se aplica a todos
los objetos seleccionados de ese tipo. Cada texto conserva sus palabras, su línea base y su lugar. Cada objeto conserva sus otros
ajustes y sus posiciones (por ejemplo el centro de un relleno radial).
Con objetos de varios tipos, **Ajustes de** elige el tipo. **Tipo de
puntada** vuelve a crear los objetos seleccionados como rellenos,
columnas de satén o contornos.

- **Hilo**: el hilo del objeto.
- **Ajustes de puntada** (en las letras: **Letras**): el tipo de puntada
  y los ajustes del tipo de objeto.
- **Funciones de máquina**: vea [Cambiar objetos](editing).
- **Posición y tamaño**: el lugar, el ancho y el alto, con **Mantener
  proporciones**; **Girar**, **Espejo** y **Centrar en el bastidor**.
  Esta parte está plegada al principio: haga clic en su título para
  abrirla. La barra de propiedades bajo la cinta también tiene el lugar y
  el tamaño.

Haga clic en el título de una parte para plegarla o abrirla. El programa
conserva las partes abiertas para cada tipo de objeto. En un panel
estrecho, la palabra de un ajuste está en la información sobre
herramientas de su control deslizante.

## Los ajustes de las puntadas

- **Densidad** (espaciado): la distancia entre filas o puntadas de satén.
  Más pequeña es más densa. 0,4 mm es lo normal. Demasiado densa vuelve
  rígida la tela y puede romper agujas.
- **Longitud de puntada**: la longitud de las puntadas de relleno y
  rectas. Las puntadas cortas siguen mejor las curvas; las largas son más
  rápidas.
- **Ángulo**: la dirección de las filas de un relleno. La herramienta
  **Ángulo** lo define con dos clics.
- **Compensación de tiro**: ancho extra, porque las puntadas encogen la
  tela. La tela elástica necesita más.
- **Dividir puntadas de más de**: las puntadas de satén más largas reciben
  puntos de aguja extra, para que no se enganchen.
- **Puntadas cortas en curvas**: puntadas más cortas en el interior de las
  curvas cerradas y en un lado al que las puntadas llegan con un ángulo
  pequeño, para que el hilo no quede demasiado denso allí.
- **Omitir la última puntada**: la columna termina una puntada antes, en
  el otro lado. Úselo donde una columna se une con la siguiente.
- **Líquido**: el ángulo de puntada cambia de forma uniforme a lo largo de
  la columna, también donde las líneas de ángulo de puntada lo giran
  bruscamente.
- **Relieve (espuma 3D)**: vea [Decoración especial](specialty).

## Base

La base son puntadas bajo las puntadas superiores que sujetan la tela y
levantan las puntadas superiores.

| Base | Uso |
|---|---|
| Normal | El programa elige la base según el tamaño del objeto. |
| Ligero | Menos base, para tela fina o delicada. |
| Fuerte | Más base, para tela blanda, elástica o de pelo alto. |
| Doble | Dos capas que se cruzan: dos zigzags en las columnas, dos capas de tatami en los rellenos. |
| Encaje | Para encaje independiente: una recta dos veces a lo largo del borde, después un zigzag o filas a través. |
| Ninguno | Sin base. Úselo para texto pequeño y detalles finos. |
| Capas propias | Usted elige las capas, su separación, su ángulo y su distancia al borde. |

**Capas propias** empieza con las capas que el objeto borda ahora; sus
puntadas no cambian hasta que usted cambia una capa. En un texto, todas las
letras reciben una sola lista: la de la mayoría de las letras. Donde las
letras estrechas y anchas tienen capas distintas, las demás cambian. La lista
muestra las capas en el orden de bordado: cambie el tipo de una capa,
muévala, quítela o añada otra. Una columna tiene puntadas centrales,
puntadas de borde y zigzags; un relleno tiene puntadas de borde y filas. Una
distancia negativa al borde pone la capa más allá del borde, por ejemplo
para sujetar un pelo alto alrededor del objeto. Haga un estilo del objeto
para usar sus capas en otros objetos.

**Base para cada sección** (rellenos con filas rectas): cada parte del
relleno borda su base y después sus filas. Úselo cuando un relleno grande
con agujeros o brazos mueve la tela antes de bordar sus filas.

La tela del diseño (Bastidor > Tela) cambia la base de los objetos que
tienen base automática.

## Efectos de las columnas

![Espaciado automático](sample:try-auto-spacing)

![Borde dentado](sample:try-jagged)

![Desvanecer al final](sample:try-fade)

La parte **Efectos** de Propiedades del objeto cambia cómo se borda una
columna de satén:

- **Espaciado de acordeón**: el espaciado cambia del inicio al final, para
  sombrear. **Personalizado**: defina el espaciado en puntos a lo largo
  del objeto. Los rellenos de filas, anillos y motivos también lo tienen.
- **Puntada a mano**: los puntos de aguja se mueven un poco al azar, así
  las puntadas parecen cosidas a mano. **Aspecto a mano** tiene un valor para
  cada tipo de movimiento: a lo largo de las puntadas (largas y cortas), a
  través de las puntadas (otros ángulos) y puntadas más gruesas (algunas se
  bordan tres veces). **Variante** da otro aspecto al azar.
- **Cordón**: una línea, una parada para poner un cordón sobre ella, y
  después un zigzag abierto que sujeta el cordón. Ponga el ancho, el color y
  el nombre del cordón: el zigzag se ajusta al ancho, la vista 3D muestra el
  cordón, y la hoja de trabajo muestra su longitud. Un cordón no es un hilo,
  así los colores del diseño no cambian.
- **Esquinas**: **Inglete** (el borde exterior acaba en punta), **Recto**
  (el borde exterior se corta recto) o **Solapar** (la columna termina y
  una nueva empieza sobre la esquina).
- **Giro en esquinas** (esquinas en inglete de una línea cerrada, como un
  trazado de borde): dónde empiezan a girar las puntadas antes de una
  esquina. Con 0 giran en la esquina; un valor mayor empieza el giro antes
  y mantiene la densidad más uniforme. El valor por defecto es 1,5.
- **Salto automático**: sin puntos de aguja extra en las puntadas largas;
  las puntadas más largas de lo que permite la máquina van como saltos.
- **Espaciado medido en**: en qué lugar a lo ancho de la columna se mide
  el espaciado en las curvas (0 en el riel A, 0,5 en el centro, 1 en el
  riel B).
- **Espaciado automático**: las partes estrechas de la columna reciben un
  espaciado más abierto, las partes anchas uno más denso.
- **Borde dentado**: las puntadas del borde terminan a distancias al azar,
  para pelo o hierba. **Otro borde dentado para el lado B** da valores
  distintos a los dos lados, por ejemplo un lado limpio.
- **Compensación de tiro** en porcentaje, y **Tiro del riel B**: más tiro
  para columnas más anchas, y un tiro propio para el lado B.
- **Trapunto**: los desplazamientos van por el borde, no a través del
  interior, para que el interior se pueda acolchar.

## Esquinas de una línea con ancho

![Esquinas](sample:try-corners)

Debajo de **Esquinas** hay más ajustes para el tipo de esquina:

- **Punta más larga** (**Inglete**): cuánto sale una punta aguda, en medios
  anchos de la columna. Una punta más larga se corta plana. Con 1 las
  esquinas son planas; con 5 también una esquina muy aguda conserva su
  punta.
- **Esquinas desde** (**Recto** y **Solapar**): la línea tiene una esquina
  donde gira más que este ángulo. En un giro menor, la columna sigue la
  curva.
- **Superposición** (**Solapar**): cuánto pasa cada parte más allá de la
  esquina. El 50 % llena una esquina recta.

## Densidad y repeticiones de las columnas

La parte **Densidad y repeticiones** de las propiedades del objeto tiene más
ajustes para las columnas de satén y para las líneas con ancho:

- **Repetir cada puntada**: cada puntada superior se borda 3 o 5 veces en
  los mismos puntos de aguja, para líneas gruesas (también para la puntada E
  y los otros tipos). Use con ella una separación mayor.
- **Separación para el hilo**: la separación en porcentaje. **Según el
  hilo** la toma del grosor del hilo: cerca del 82 % para un hilo de grosor
  60 y del 183 % para uno de grosor 12.
- **Tabla propia para el espaciado automático** (con **Espaciado
  automático** activado): la separación para cada ancho de la columna. La
  primera tabla da las puntadas del espaciado automático sin tabla.
- **Puntadas cortas por debajo de** y **Más cortas en** (con las puntadas
  cortas en curvas activadas): a qué distancia entre los puntos de aguja de
  un lado empiezan las puntadas cortas, y cuánto más cortas son. Los valores
  normales son 0,25 mm y 15 %.

Un estilo guarda estos ajustes para otros objetos, y las propiedades
actuales los dan a los próximos objetos que dibuje.

## Las propiedades actuales

Los objetos nuevos reciben las **propiedades actuales**: los ajustes de
la barra de propiedades y del panel Estilos. **Bastidor > Hacer actual**
toma los ajustes de los objetos seleccionados; **Aplicar actual** da las
propiedades actuales a los objetos seleccionados. Vea [Telas, estilos y
plantillas](fabrics-and-styles).

## Tipos de puntada

Cada tipo de objeto tiene tipos de puntada: las líneas pueden ser rectas
de motivo o columnas, las columnas pueden ser zigzag, puntada E y más, los
rellenos pueden ser de contorno, espiral, de motivos y más. Vea [Tipos de
puntada](stitch-types).
