---
id: own-lessons
title: 自分のレッスンを書く
group: reference
keywords: 自分のレッスン, レッスンを書く, 教える, 研修, 新人, お店, コース, emblesson, レッスンの共有, レッスンの読み込み
---
# 自分のレッスンを書く

お店のスタッフ向けにレッスンを書けます。帽子のバッジの作り方や、注文の準備のしかたなどです。レッスンは、末尾が `.emblesson` のテキストファイルです。このソフトのレッスンと同じように、手順を 1 つずつ示し、クリックする場所に印を付け、デザインを確かめます。

## レッスンの追加と共有

- レッスンを追加するには、**マイアセット**の**レッスン**で**読み込み**を使います。[すべてのチュートリアル](tutorials)の「自分のレッスン」に表示されます。
- そこの**エクスポート**で、自分のすべてのレッスンを 1 つの zip ファイルに書き出し、お店のほかのコンピューターで使えます。

## 例

テキストエディター(たとえばメモ帳)でこのテキストを作り、`gold-dot.emblesson` という名前で保存します。
（メモ帳では、先に **ファイルの種類** を **すべてのファイル** にします。そうすると、名前の最後に `.txt` が付きません。）

```
title = "A gold dot with a border"
minutes = 5
text = """
Our first badge, for new people in the shop.

## Draw the dot

1. Click **Ellipse**.
2. Drag from corner to corner. Hold Ctrl to get a circle.

## Add the border

1. Click the dot with the **Select** tool.
2. Click **Border**. The window shows the settings of the border.
"""

[[step]]
item = ["Draw the dot", 1]
open = "first-steps"

[[step]]
command = "Digitize > Basic Shapes > Ellipse"

[[step]]
item = ["Draw the dot", 2]
drag = [[-30.0, -30.0], [30.0, 30.0]]
holding = ["ctrl"]
expect = { objects = 1 }

[[step]]
item = ["Add the border", 1]
command = "Digitize > Select > Select"

[[step]]
click = [0.0, 0.0]
expect = { selected = 1 }

[[step]]
item = ["Add the border", 2]
command = "Digitize > Decorate > Border"
expect = { window = "Border" }
```

## レッスンの部分

- `text` はユーザーが読む文章です。`##` の行から新しい節が始まり、番号付きの項目が手順です。語の両側に星を 2 つずつ付けると太字になります。
- `[[step]]` はユーザーがする 1 つの操作です。`item` は、どの番号付き項目の操作かを節と番号で示します。
- タブ、コマンド、ボタン、ウィンドウの名前は英語の名前です。レッスンはソフトのどの言語でもそれを見つけます。
- キャンバスの点は中心からの mm です。右と下がプラスです。
- `expect` は確認です。デザインがそのとおりになると、レッスンが進みます。

| 手順 | ユーザーがすること |
|---|---|
| `open` | このソフトの開始デザインを開きます。 |
| `command` | コマンドをクリックします: 「Tab > Panel > Command」。 |
| `click`, `clicks`, `drag` | キャンバスでクリックまたはドラッグします。 |
| `thread` | デザインの糸をクリックします。 |
| `button`, `field`, `type`, `set`, `choose` | ウィンドウで操作します: ボタン、入力欄、文字、値、一覧。 |
| `key`, `close` | Enter、Escape、Delete、Tab を押すか、ウィンドウを閉じます。 |

`expect` の確認は `objects`、`selected`、`kinds`、`threads`、`colors`、`holes`、`window`、`on`、`fabric`、`shows` です。

## レッスンにできないこと

レッスンはほかの人から届くことがあるので、できることは少しだけです。印を付けて確認するだけで、操作はすべてユーザーがします。ファイルの書き出し、送信、スクリプトの実行、オプションの変更はできず、**代わりに実行**もありません。ファイルが正しくないときは、読み込むときに手順と理由を示します。
