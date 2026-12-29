---
id: lettering
title: Letras y monogramas
group: design
keywords: letras, texto, nombre, fuente, recorte, superposición, fuente de bordado, truetype, opentype, rango de tamaños, texto pequeño, altura, espaciado entre letras, interlineado, interletraje, alinear, línea base, arco, círculo, línea, envolvente, arte de letras, orden de bordado, cortes, saltos, letra, remodelar, alfabeto, fuente de mapa de bits, monograma, iniciales, nombres de equipo, lista de nombres, csv, diseños de teclado, quiosco, tienda, inglete, esquinas en inglete, esquina, negrita, cursiva, subrayado, estilo, vertical, apiladas, dirección del texto, fuente especial, contorno, dos colores, espuma, aplique, griego, cirílico, combinar fuentes, equipos, nombre de archivo, contraseña, bloquear, banner
---
# Letras y monogramas

La pestaña **Letras** añade texto. El tutorial [Un nombre en un
arco](tutorial-lettering) muestra los primeros pasos.

## Añadir letras

![Letras](sample:try-lettering)

1. Haga clic en **Letras > Letras**. Se abre la ventana Letras.
2. Escriba el texto. **Intro** empieza una línea nueva. El lienzo muestra
   las letras mientras escribe, en el centro del bastidor. Para ponerlas en
   otro lugar, haga clic allí: el texto empieza en ese punto. Para definir
   también la altura, arrastre un recuadro en el lienzo: las letras tienen
   la altura del recuadro. Puede hacer clic o arrastrar antes o después de
   escribir.
3. Seleccione una fuente, defina la **Altura** y el **Tipo de puntada**.
   La lista de fuentes muestra cada nombre en su propia fuente. Señale un
   nombre, y el lienzo muestra su texto en esa fuente. La altura es la
   altura de las letras mayúsculas; en un texto japonés, chino o coreano,
   es la altura de sus caracteres. Para ese texto en una fuente TrueType,
   la ventana muestra la altura más pequeña a la que sus trazos se bordan
   bien; con **Automático**, un trazo de menos de 0,8 mm se borda como
   puntada recta.
4. Haga clic en **Añadir letras** (o **Ctrl+Intro**). **Esc** o **Cancelar**
   cierra la ventana y quita lo que muestra. Después de **Añadir letras**,
   la herramienta es **Seleccionar** de nuevo.

Para cambiar el texto después, haga doble clic en las letras, o haga clic
derecho en ellas y seleccione **Editar texto…**.

## Fuentes

Hay dos tipos de fuentes:

- Las **fuentes de bordado** tienen letras de bordado ya hechas. Se bordan
  mejor. Cada una tiene un **rango de tamaños** (la altura de las
  mayúsculas): la lista de fuentes lo muestra, y Propiedades del objeto
  avisa cuando el texto está fuera del rango. Con el programa vienen 108
  fuentes de bordado.
- Fuentes **TrueType** y OpenType del ordenador. El programa crea las
  letras a partir de sus contornos: columnas que siguen los trazos
  (**Automático**: satén, con puntadas divididas en los trazos de más de
  7 mm de ancho; si los trazos del texto tienen más de 12 mm, filas de
  tatami), o todo **Satén** o todo **Relleno**. Donde se cruzan dos
  trazos, uno pasa y el otro termina en sus lados, para que el hilo no
  quede dos veces allí.

**Letras > Fuentes** abre la lista de fuentes: busque, vea una vista
previa y el rango de tamaños, y muestre **Todo**, **Bordado**,
**TrueType**, **Para texto pequeño** (fuentes de bordado para letras desde
4 mm de alto) o **Para texto grande** (las fuentes de relleno). **Usar
para las letras seleccionadas** cambia la fuente de la selección.

Las letras de las fuentes de bordado del programa se bordan con pocos
cortes: la aguja pasa de un trazo al siguiente por debajo de las puntadas.
Diez de las fuentes son fuentes **afinadas**: cada una de sus letras se
revisó. Las listas de fuentes muestran primero las fuentes afinadas, y la
lista de **Letras > Fuentes** las marca. Las letras de las fuentes
TrueType y OpenType tienen el mismo orden de bordado cuando las usa por
primera vez: el programa lo busca mientras escribe, y una letra nueva
puede aparecer un momento sin su orden.

Diez de las fuentes de bordado son **fuentes de relleno**. Sus nombres
terminan en «Fill», por ejemplo Slab Heavy Fill. Cada letra de una fuente
de relleno se borda como un relleno, no como columnas de satén, de modo
que toda la forma de una letra gruesa tiene puntadas. Use las fuentes de
relleno para texto grande: su rango de tamaños empieza en 15 mm o más y
llega a 300 mm. Los ajustes de **Relleno** de las letras determinan cómo
se bordan. La puntuación de calidad de una fuente de relleno tiene su
propia medida (qué parte de las letras es demasiado estrecha para un
relleno en el tamaño más pequeño), por eso **Ordenar por > Calidad**
muestra las fuentes de relleno después de las otras fuentes de bordado.
Las demás fuentes de bordado del programa tienen letras de satén, y cada
una tiene también sus letras como rellenos. Hasta el tamaño más grande de
sus columnas de satén, una fuente borda letras de satén. Por encima de
ese tamaño borda sus letras de relleno; así cada fuente llega a 300 mm y
una palabra tiene un solo aspecto. La ventana Fuentes muestra el tamaño
del cambio. **Tipo de puntada** en la ventana Letras selecciona una de
las dos para todo el texto: **Satén** o **Relleno**. Las fuentes para
texto pequeño solo tienen letras de satén.

Cada fuente de bordado tiene una **puntuación de calidad** de 0 a 100. La
puntuación dice lo bien que se bordan las letras de la fuente. La lista de
fuentes la muestra en palabras (**la mejor calidad**, **buena calidad** o
**algunos fallos**), y **Ordenar por > Calidad** pone primero las fuentes
con las mejores puntuaciones. Seleccione una fuente para ver su puntuación y
estas medidas:

- qué parte de las formas de las letras cubren las puntadas,
- qué parte de las columnas de satén es demasiado estrecha en el tamaño más
  pequeño de la fuente (el extremo en punta de una columna no cuenta),
- qué parte de las columnas de satén tiene puntadas demasiado largas en el
  tamaño más grande de la fuente,
- qué parte de las puntadas queda fuera de las formas de las letras,
- qué parte de las letras tiene dos capas de puntadas.

Cada fuente del programa tiene una puntuación de 65 o más. Una fuente que
usted convierte recibe su puntuación al convertirla. El rango de tamaños de
una fuente mantiene sus trazos finos lo bastante anchos en el tamaño más
pequeño; por eso una fuente con trazos finos y gruesos tiene un rango
pequeño.

**Más fuentes** abre la página del programa en internet. Los **paquetes de
fuentes** de allí tienen 30 fuentes de bordado más: fuentes sin serifas,
decorativas, con serifas y caligráficas, y dos fuentes
japonesas (Noto Sans JP y Zen Maru Gothic, con los kana y los 2136 kanji
jōyō). Descargue un paquete
y añádalo con **Archivo > Mis recursos > Importar un paquete**. El archivo
`shokujodx-fonts-all.zip` tiene las fuentes de todos los paquetes, para una sola
importación. El programa no descarga nada por sí mismo.

Una fuente de versiones anteriores ya no está en el programa: Great
Vibes. Su puntuación era inferior a 65 cuando salió del programa. Un
diseño que la tiene se queda como está. Para cambiar su texto, añada el
paquete de fuentes **Fonts of earlier versions**. Slab Heavy, Fat Face
Serif y Shrikhand salieron del programa con ella, y ahora están de nuevo
en el programa.

**Convertir en fuente de bordado** crea una fuente de bordado a partir de
una fuente TrueType, con un nombre, un rango de tamaños y un tipo de
puntada. Compruebe que la licencia de la fuente le permite cambiarla.
Con **Pocos cortes**, el programa busca el orden de bordado de cada
letra, como lo tienen las fuentes del programa: la aguja pasa de un trazo
al siguiente por debajo de las puntadas, y las columnas llegan a las
esquinas. Esto tarda más; una barra muestra hasta dónde ha llegado la
conversión, y **Parada** la termina.
Con el tipo de puntada **Automático**, el programa crea cada letra con
columnas de satén y como relleno, y conserva la que se borda mejor. Un
relleno solo es mejor en una fuente para letras grandes (un rango de
tamaños desde 15 mm): allí, una letra cuyas columnas dejan abierta una
parte de su forma pasa a ser un relleno.

**Fuente de Ink/Stitch…** convierte una fuente de letras de Ink/Stitch
en una fuente de bordado: elija la carpeta de la fuente (con font.json y
ltr.svg). Cada letra conserva sus partes en el orden de la fuente, y la
base, la compensación de tiro y el ángulo de relleno de cada parte; el
objeto de letras fija la separación. Tras la conversión, una nota muestra
la licencia de la fuente. Compruebe que la licencia le permite usarla.

### Fuentes especiales

Otros paquetes de fuentes tienen fuentes con un aspecto especial:

- **Fuentes de contorno y de dos colores**: contornos, letras con borde y
  letras con sombra. Una fuente de dos colores trae su segundo hilo; se cambia
  en las propiedades del objeto.
- **Fuentes para espuma y de aplique**: columnas anchas para una lámina de
  espuma y letras de tela. Las letras de una fuente de aplique se bordan como
  un solo aplique: la máquina se detiene una vez para la tela y otra para
  cortarla. Las partes pequeñas, como los acentos, son puntadas, no tela.
- **Fuentes de monograma**: tres letras forman un círculo o un rombo. Úselas
  en la ventana Monograma.
- **Griego y cirílico**: dos fuentes con estas letras. Son una prueba: las
  personas que leen estas escrituras aún no las han revisado. Mire la hoja de
  prueba antes de bordar.
- **Hebreo**: Hebrew Sans (desde 8 mm) y Hebrew Slab (desde 10 mm), con las
  formas finales, geresh, gershayim, maqaf y el signo del séquel, y con letras
  latinas. El texto va de derecha a izquierda. Estas letras también son una
  prueba. Las fuentes no tienen puntos vocálicos (niqud): el programa muestra
  qué caracteres no se bordan.

**Crear una fuente especial…** en la lista de fuentes crea una de estas fuentes
a partir de una fuente de bordado. Es una fuente suya; la primera fuente queda
como está.

**Convertir en fuente de bordado** tiene más ajustes en partes cerradas:

- **También las letras de**: letras griegas, cirílicas o hebreas, si la fuente
  las tiene (también una prueba).
- **Trazos**: cómo las letras se convierten en columnas: los remates, el ángulo
  donde se corta un trazo, las esquinas y cuánto se solapan las columnas. Los
  ajustes estándar van bien para la mayoría de las fuentes.

## Árabe, devanagari y ligaduras

Con una fuente TrueType u OpenType, el programa da forma al texto como lo
hace un procesador de textos:

- **Ligaduras y letras unidas.** Una fuente con ligaduras hace una sola
  letra de «fi» o «ff», y una fuente caligráfica usa las formas de sus
  letras que se unen.
- Las letras **árabes** se unen y tienen la forma que corresponde a su
  lugar en la palabra. El texto va de derecha a izquierda, también en una
  línea con palabras latinas o cifras, y se borda en el orden de lectura.
- Las letras **devanagari** forman conjuntos, y un signo vocálico que se
  escribe antes de su consonante va en ese lugar.

Dos fuentes para estos sistemas de escritura vienen con el programa:
**Tajawal** (árabe) y **Poppins** (devanagari). También puede usar una
fuente de su equipo. Si la fuente no tiene un carácter de su texto, la
ventana Letras muestra qué caracteres no tienen letra.

Una ligadura, o una letra con sus signos, es una sola letra del rótulo: se
mueve, se gira y se cambia como una. Las fuentes de bordado tienen una
letra para cada carácter y no dan forma al texto.

## Hoja de prueba de fuente

**Letras > Hoja de prueba de fuente** (o **Hoja de prueba** en la lista de
fuentes) crea un diseño nuevo con las letras de una fuente, para bordarlo y
verlo:

- **Menor**, **Mediano** y **Mayor**: los tamaños del rango de tamaños de la
  fuente. Desactive un tamaño que no quiera, o escriba otra altura.
- **Caracteres**: las letras, cifras y signos, todos los caracteres de la
  fuente, una parte de ellos, o **Mi texto**.
- **Ancho de fila**: las filas de letras no son más anchas que esto.
  Empieza con el ancho del bastidor.

Cada tamaño tiene una etiqueta con el nombre de la fuente y el tamaño. La
ventana muestra el tamaño de la hoja. Si la hoja es más grande que el
bastidor, use menos tamaños o caracteres, o bórdela en más de una
colocación (vea [Diseños más grandes que el bastidor](hooping)).

## Los ajustes de las letras

Seleccione las letras. Propiedades del objeto tiene:

- **Texto**, **Fuente**, **Altura** (la altura de las mayúsculas).
- **Espaciado entre letras**: espacio extra después de cada letra.
  **Interlineado**: la distancia entre líneas, para texto de varias líneas.
- **Alinear**: **Izquierda**, **Centro** o **Derecha**: dónde empieza el
  texto en la línea base.
- Un cambio de la fuente, de la **Altura**, del **Espaciado entre
  letras**, del **Interletraje**, de **Negrita** o de **Cursiva** deja el
  centro del texto en su sitio: el texto se agranda o se achica por sus dos
  extremos (y arriba y abajo con la altura). Un cambio del texto deja el
  comienzo del texto en su sitio. En un
  arco, un círculo o una línea, la línea base queda en su sitio, y **Alinear**
  indica dónde empieza el texto.
- **Línea base**: **Recto**, **Arco por encima**, **Arco por debajo**,
  **Círculo, en sentido horario**, **Círculo, en sentido antihorario** o
  **Línea**. Defina el **Radio** de un arco o un círculo.
- **Arte de letras** curva el texto de una línea base recta dentro de una
  forma (una envolvente): Puente, Valle, Arco por encima, Arco por debajo,
  Abombado, Pellizco, Banderín, Perspectiva, Rombo, Onda u Óvalo.
  **Cantidad** define cuánto se mueven los bordes.
- **Interletraje**: use los pares de letras de la fuente (por ejemplo
  «AV») para definir el espacio entre letras.
- **Orden de bordado**: **En el orden del texto**, **Desde el centro**
  (para gorras) o **Unión más cercana**. **Cortar huecos de más de** define
  qué huecos reciben un corte; los huecos más cortos reciben una puntada de
  desplazamiento. **Saltos, sin cortes** es para máquinas sin cortahílos.
- Los ajustes **Satén** y **Relleno** de las letras: densidad,
  compensación de tiro y base.
- **Esquinas en inglete** (en Satén): las columnas que se encuentran en
  una esquina, como en «L», «E» o «7», se bordan como una columna que gira.
  Desactivado, una columna termina y la siguiente columna empieza sobre
  ella. Una esquina aguda, como arriba de una «A», y un trazo que termina
  en otro trazo, como en «T», no cambian. Las puntadas quedan dentro de la
  forma de la letra: una esquina que no puede girar dentro de ella queda
  como un final y un comienzo. Las letras de una fuente de bordado del
  programa o de un paquete de fuentes se bordan en el orden de la fuente:
  allí, el ajuste une una esquina solo donde sus dos trazos se bordan uno
  tras otro, así que algunas esquinas quedan como un final y un comienzo.

## Espaciado, ancho e inclinación

Abra **Espaciado y forma** en Propiedades del objeto:

- **Ancho de letra** hace las letras más estrechas o más anchas, e
  **Inclinar** las inclina a la derecha o a la izquierda. La altura queda
  igual.
- **Espacio según el número de letras** es una tabla: las palabras cortas
  tienen más espacio entre sus letras y las largas menos.

**Letras > Interletraje** abre la tabla de los pares de una fuente, por
ejemplo A y V. Un cambio vale para todos los rótulos en esa fuente. Está en
un archivo suyo: la fuente no cambia. **Tomar del rótulo** hace pares con
las letras que movió con la herramienta Remodelar, y **Copiar de fuente**
toma la tabla de otra fuente. Las letras de ese texto se quedan donde
están.

**Alinear > Justificado** hace todas las líneas tan largas como la más
larga.

## Ajustar un texto a una longitud

**Ajustar a longitud > Cada línea tiene una longitud fija** mantiene cada
línea con la **Longitud** indicada cuando el texto cambia. **Cambiar
primero** dice qué cambia: el **Espaciado**, el **Ancho** o el **Tamaño**.
Cuando las letras se tocan o quedan demasiado estrechas, también cambia el
tamaño. Con **Solo el texto demasiado largo**, los nombres cortos quedan
como están. Propiedades del objeto muestra un aviso cuando las letras son
más pequeñas que el rango de tamaños de la fuente.

## Texto alrededor de un óvalo e insignias

![Texto en arco](sample:try-arc)

![Texto de insignia](sample:try-badge-text)

**Línea base** tiene dos óvalos. Ajuste **Ancho del óvalo**, **Alto del
óvalo** e **Inclinación**. La herramienta Remodelar tiene controles para
los lados y la inclinación. En una curva o una pendiente, las letras
también pueden estar verticales.

**Letras > Rótulo de insignia** hace una insignia: un texto superior en un
arco, un texto en el centro y un texto inferior que se lee al derecho. Es
un solo objeto. Cada texto conserva su lugar cuando usted cambia otro.

## El orden de las letras

**Orden de bordado** tiene dos ajustes más para el texto:

- **De derecha a izquierda** borda cada línea desde su última letra, y cada
  letra desde su lado derecho.
- **Orden de las líneas**: **Desde arriba**, **Desde abajo** o **Ida y
  vuelta**.

**Unir las letras por la línea base** une las letras de una palabra con
puntadas de corrido en la línea base, sin corte de hilo. Úselo donde esas
puntadas se puedan ver o donde un borde las cubra.

## Tipos de puntada de las letras

En **Satén**, **Tipo de columna** da a las letras otra puntada: zigzag,
puntada E, motivos, contorno y más. En **Relleno**, **Tipo de relleno**
hace lo mismo para las letras con relleno. **Borde dentado** hace los
bordes irregulares, como de piel. El texto sigue siendo texto: puede
escribir en él. Los tipos abiertos tienen más cortes que el satén, porque
ninguna puntada oculta el camino de la aguja.

## Caracteres que no están en el teclado

**Letras > Caracteres** muestra todos los caracteres de la fuente. Escriba
una letra para verla con sus acentos, un nombre como corazón o un código
como U+20AC. Un clic pone el carácter en el texto, en el cursor.

## Letras de más de un color

**Colores** en Propiedades del objeto da los hilos del diseño a las letras
por turno: **Cada letra**, **Cada palabra** o **Cada línea**. Haga clic en
un hilo de la fila para quitarlo. **Un hilo** da de nuevo a todas las letras
el hilo del objeto. Para una sola letra, selecciónela con la herramienta
Remodelar y ajuste su **Hilo**; **Palabra** y **Línea de texto** dan el hilo
a las letras de su alrededor. La floritura y el subrayado también pueden
tener su hilo.

El programa borda juntas las letras de un hilo, con los menos cambios de
color. Las letras que se superponen, como en las fuentes de escritura,
conservan su orden, así que necesitan más cambios.

Una letra de un alfabeto que usted hace con objetos de dos hilos o más
conserva sus colores: **Color 2 de la fuente**, etc., eligen sus hilos.

Los programas de una versión anterior no pueden abrir un diseño con esas
letras, ni con texto en un óvalo o una insignia, ajustado a una longitud, con
una floritura, con inclinación o ancho propios, o con letras que se bordan de
derecha a izquierda.

Un cambio de color en una puntada termina en las siguientes letras que tienen
un hilo propio.

## Florituras

**Floritura** (debajo de los botones **Estilo**) añade un adorno en los
extremos de cada línea de texto o debajo de ella: un trazo ondulado,
volutas u hojas. Cambia con el texto, la fuente y la altura. Ajuste su
lugar y su tamaño.

## Negrita, cursiva y subrayado

Los botones de **Estilo** están en **Propiedades del objeto** de las
letras:

- **B** (Negrita) e **I** (Cursiva) usan la variante negrita o cursiva de
  la fuente cuando la fuente la tiene. Si no, el programa crea el estilo:
  la negrita hace más ancha cada columna de satén y más grande cada
  relleno, la cursiva inclina las letras.
- **U** (Subrayado) añade una barra de satén debajo de cada línea de
  texto. Ajuste la **Separación del subrayado** (desde la línea base) y el
  **Ancho del subrayado**. En un arco o un trazado, la barra sigue la
  línea.

## Texto apilado

**Dirección del texto** en **Propiedades del objeto** pone **Apiladas, de
arriba abajo** o **Apiladas, de abajo arriba**: cada letra queda derecha,
una debajo de otra, como en un letrero. Cada línea del texto es una
columna, y las columnas van de izquierda a derecha. **Alinear** pone el
principio, el centro o el final de cada columna en el punto de inicio. El
texto apilado no tiene arco, envolvente ni subrayado. Para girar 90° una
línea entera de texto, gire el texto.

## Letras sobre una línea

**Letras sobre línea** pone letras sobre una línea que usted dibuja:
seleccione las letras, haga clic en el comando, y después haga clic en la
línea. O seleccione primero las dos. La línea pasa a ser la línea base.
Con la herramienta Remodelar, arrastre los nodos de la línea para
cambiarla.

## Cambiar una letra

Haga clic en **Remodelar**, y después en una letra. Arrastre la letra, o
defina su **Interletraje**, **Mover a lo largo**, **Mover hacia abajo**,
**Tamaño** y **Girar** en Propiedades del objeto. Una letra de una fuente
TrueType puede tener su propio tipo de puntada y su propia base.
**Restablecer letra** y **Restablecer todas las letras** quitan los
cambios hechos a mano.

## Letras superpuestas

Cuando dos textos se superponen, seleccione uno o los dos y haga clic en
**Arte > Combinar formas > Quitar superposiciones** (o seleccione los dos y haga
clic en **Aplanar**). El texto de detrás recibe un **recorte**: no se cose
donde lo cubren objetos que se cosen después. Las letras de satén siguen
siendo de satén.

El recorte sigue cada cambio: mueva, gire o escriba en un texto, añada un
texto delante o cambie el orden de bordado, y el corte cambia con él. En
**Propiedades del objeto > Recorte**, **Coser alrededor de los objetos de
delante** activa o desactiva el recorte de las letras seleccionadas.
**Superposición** indica cuánto entran las letras debajo de los objetos de
delante.

## Alfabetos

**Letras > Alfabetos** crea sus propios alfabetos de bordado:

1. Haga clic en **Alfabeto nuevo** y escriba un nombre.
2. Defina la **Altura de letra** y **Línea base en**, y después haga clic
   en **Añadir guías**.
3. Dibuje la letra entre las guías con las herramientas de digitalizar.
4. Seleccione sus objetos, escriba su **Carácter** y haga clic en **Crear
   letra**.

**Importar** lee una fuente de bordado (.embfont) o una fuente de mapa de
bits (.bdf, .fon). Si ya tiene una fuente con su nombre, la nueva recibe un
número. **Exportar** escribe el alfabeto. **Renombrar** y
**Eliminar** lo cambian.

Los colores de los objetos se quedan: una letra de objetos con dos hilos tiene
dos colores en la fuente. Un objeto de aplique hace una letra de tela.

**Desde la altura** hace otra versión de una letra para letras grandes, por
ejemplo con más detalle. Con 0, la letra sirve para todas las alturas. La lista
bajo las letras muestra las versiones; un clic elimina una.

**Combinar fuentes** crea un alfabeto nuevo con dos fuentes de bordado, por
ejemplo una fuente y los acentos de otra. Las letras toman la altura de la
primera fuente. Las dos fuentes quedan como están.

## Corregir una letra de una fuente

Puede cambiar una letra de una fuente de bordado, también de una fuente que
viene con el programa. En **Letras > Alfabetos**, bajo **Correcciones de
letras**:

1. Seleccione la **Fuente** y escriba el **Carácter**.
2. Haga clic en **Colocar letra**. Los objetos de la letra están en el
   diseño, entre guías, en su orden de bordado.
3. Cambie los objetos: el orden (el panel Secuencia), la dirección
   (**Invertir dirección**), la forma, la base o la compensación de tiro.
4. Seleccione los objetos y haga clic en **Guardar corrección**.

Las letras nuevas usan la letra corregida. Las letras que ya están en un
diseño cambian cuando cambia su texto o su fuente. **Quitar corrección**
devuelve la letra de la fuente.

- **Mantener el orden de bordado**: la letra borda sus objetos en su orden,
  cada columna de su inicio a su final. Si está desactivado, el programa
  busca el orden.
- **Mantener los ajustes**: la letra conserva la base, la compensación de
  tiro y el ángulo de relleno de cada objeto.

Las correcciones de una fuente son un archivo en la carpeta `corrections`
de su carpeta de fuentes (**Mostrar archivo**). Una versión nueva del
programa las conserva.

## Monogramas

![Monograma](sample:try-monogram)

**Letras > Monograma** crea de una a tres iniciales en un estilo, con un
borde y adornos.

- **Iniciales**: por ejemplo «JMK». **Estilo**: Una letra, Bloque,
  Clásico (central grande), Apilado, Rombo u Óvalo. **Altura**: la altura de
  la inicial más grande.
- **Borde**: la **Forma** (círculo, óvalo, cuadrado, cuadrado redondeado,
  rombo, círculo doble), la **Puntada** (satén, puntada recta, recta
  triple), el **Ancho** y el **Espacio hasta el borde**.
- **Adornos**: punto, rombo, estrella, corazón, hoja o voluta, a la
  izquierda y a la derecha, arriba y abajo, o en los cuatro lados.
- **Plantillas** define todo esto a la vez. **Guardar como plantilla**
  conserva sus ajustes.

Con un monograma seleccionado, la ventana lo cambia.

Las partes cerradas de la ventana tienen más:

- **Puntadas de las iniciales**: otro tipo de puntada para las letras.
- **Más bordes**: hasta cuatro bordes, uno alrededor del otro, cada uno con su
  forma, puntada, color y espacio.
- **Adornos sueltos**: hasta ocho, cada uno con su lugar, tamaño, color y
  puntada. **De los objetos seleccionados** y **De un archivo…** hacen un adorno
  de un diseño suyo.

## Nombres de equipo

**Letras > Nombres de equipo** crea un diseño con muchos nombres (y
números):

1. Seleccione un objeto de letras del diseño (por ejemplo el nombre), y
   haga clic en **Añadir las letras seleccionadas como columna**. Añada más
   columnas, por ejemplo un número.
2. Escriba los nombres, **Pegar una lista** (un nombre por línea) o
   **Importar CSV**. **Cant.** define cuántos de cada uno se bordan.
3. **Ajustar al ancho** hace más pequeño un nombre largo, para que tenga
   como mucho este ancho.
4. **Guardar cada nombre…** escribe un archivo de máquina para cada nombre,
   en una carpeta. **Todo en un diseño** pone todos los nombres en un
   diseño (una pestaña nueva), color por color, y con las
   colocaciones que los nombres necesiten. **Producir colocaciones** escribe
   un archivo para cada colocación (vea [Diseños más grandes que el
   bastidor](hooping)). En un bastidor con más de una posición, y sin
   bastidor, los nombres quedan en una parte.

El hilo de una letra pasa a los nombres según su lugar: si la primera letra
es azul, cada nombre tiene la primera letra azul. Una palabra o una línea con
un solo hilo lo da a toda la palabra o a toda la línea, y los hilos por turno
siguen por turno. Una letra después del final del texto del diseño recibe el
hilo del objeto. Los otros cambios de una letra (su kerning, su giro) se
quedan solo si el nombre tiene la misma letra en ese lugar.

**Añadir una columna para el nombre de archivo** hace una columna que no se
borda: sus valores van en el nombre del archivo de cada nombre, por ejemplo el
número de un pedido. Los caracteres que un sistema de archivos no acepta pasan
a ser «_». **Guardar cada nombre…** nunca escribe sobre un archivo que no sea de
los nombres de este diseño.

**Mis equipos** guarda listas para usarlas otra vez: escriba el **Nombre del
equipo** y haga clic en **Guardar el equipo**. **Usar** pone los nombres de un
equipo en la lista del diseño. Los equipos son archivos de la carpeta `teams`,
junto a los ajustes del programa. El programa no los envía a ningún sitio.

## Diseños de teclado

**Letras > Diseños de teclado** escribe con una colección de diseños, uno
para cada tecla (por ejemplo una colección de imágenes pequeñas).
Seleccione la **Colección**, escriba el **Texto**, defina la **Altura** y
el **Espaciado**, y haga clic en **Añadir al diseño**. Para crear su
propia colección, seleccione objetos y haga clic en **Asignar la
selección a esta tecla**.

El programa tiene cuatro colecciones: letras con sombra, bloques de juguete,
medallas y letras con una flor. Para una tecla de su propia colección:

- **Dibujado para la altura de mayúscula**: el diseño conserva su tamaño junto
  a las otras teclas, por ejemplo una minúscula. Si está desactivado, la altura
  del diseño pasa a ser la de una mayúscula.
- **Distancia a la tecla siguiente** y **Bajo la línea base** definen el lugar
  del diseño. Haga clic en **Guardar la posición**.

## El quiosco de letras

**Letras > Quiosco de letras** es una pantalla grande para una tienda: un
producto, un nombre, una fuente y un color de hilo, y después guardar,
producir o enviar a USB. Vea [Tutorial: un nombre en un
arco](tutorial-lettering).

**Ajustes del quiosco**, en el quiosco, tiene los ajustes para el dueño de la
tienda: una **Pancarta** (por ejemplo el nombre de la tienda), el **Máximo de
letras** de un texto, **Dos líneas**, **Monogramas** y una **Contraseña**.
Los visitantes ven las fuentes de bordado del programa y de sus paquetes de
fuentes. **Fuentes**, en los ajustes, elige otras, también fuentes que usted
creó. Si un texto tiene más letras que el límite, o que las de un monograma, el
quiosco muestra qué letras no se bordan. **Guardar el diseño** espera hasta que
todas las letras se bordan y el diseño cabe en el bastidor.

Con una contraseña, el quiosco se abre bloqueado. Un visitante puede hacer un
nombre y hacer clic en **Guardar el diseño**: el proyecto y el archivo de
máquina van a la carpeta de los **Pedidos**, y no se escribe sobre ningún
archivo. **Salir del quiosco** y el botón de cerrar la ventana piden la
contraseña. El programa se inicia otra vez en el quiosco bloqueado, hasta que
usted sale con la contraseña.

El bloqueo mantiene a los visitantes en el quiosco. No protege el ordenador:
quien puede usar los otros programas o los archivos del ordenador puede cerrar
el programa o quitar la contraseña. Para un ordenador que se queda solo con los
visitantes, use también el modo quiosco de su sistema.

**¿No sabe la contraseña?** Cierre el programa con el administrador de tareas
del ordenador. Elimine el archivo `kiosk.json` de la carpeta de ajustes del
programa (Windows: `%APPDATA%\ShokujoDX`). El quiosco ya no tiene contraseña.
Sus otros ajustes también se van; sus diseños, fuentes y equipos se quedan.

## Consejos

- Por debajo de unos 5 mm, las letras pierden su forma. Use una fuente
  **Para texto pequeño**, o haga el texto más grande. El texto pequeño no
  necesita base.
- Las letras en relieve (puff) sobresalen de la tela: vea [Decoración
  especial](specialty).
- En las gorras, use el orden de bordado **Desde el centro**.
