# Namazu Client

<img src="packaging/icons/namazu.png" alt="Namazu Client" width="160" />

> **Minecraftの公式製品ではありません。MojangおよびMicrosoftの承認や提携はありません。**
> NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.

> [!WARNING]
> 公式アプリとは動きが違うため、サーバーの不正対策に検知され、BANされることがあります。
> 使ってよいかはサーバーのルールで確かめ、自分の責任で使ってください。

Minecraft 統合版サーバーに接続できる非公式クライアントです。
[Cinnabar](https://github.com/cinnabar-mc/cinnabar) を改造して作っています。

## 追加した機能

| 機能 | 内容 |
| --- | --- |
| アーマーHUD | 装備中の防具と耐久値をホットバー風の枠で表示 |
| シュルカープレビュー | 持ち物でシュルカーボックスを選ぶと、27マス全部を箱の色の枠で表示 |
| ズーム | 1.5倍から20倍。好きなキーやコントローラーのボタンに割り当て可能。ズーム中はマウスのホイールで倍率を変更。スマホは画面のボタン |
| FPS / Ping / CPS | 画面に表示 |
| TPS | サーバーの速さの目安を表示（サーバーから届く時刻をもとにした推定値） |
| ネームタグ | 三人称視点で自分のネームタグを表示 |
| トーテムカウンター | 持っている不死のトーテムの数を表示 |
| インベントリ | ホットバー以外の持ち物を表示 |
| エフェクト表示 | かかっている効果と残り時間を表示 |
| フルブライト | 暗い場所を暗視のように明るく表示（最初はオフ） |
| Java戦闘 | 剣などの振り方と攻撃の溜めをJava版風に表示（最初はオフ） |

## コマンド

チャットに入力します。サーバーには送信されません。

| コマンド | 内容 |
| --- | --- |
| `/namazu` | 表示の位置と大きさを変える。中央の「モジュール」から機能の一覧と設定を開く |

## 入れ方

Minecraftのファイルは入っていません。初回起動時にMinecraftのEULAへの同意が求められ、
同意するとMojangの公開素材をダウンロードします。Minecraftを持っている人だけが使えます。

- **iPhone / iPad** (iOS 17以降): 署名なしの `.ipa` です。Sideloadlyなどで自分のApple IDを使って
  入れます。無料のApple IDでは7日ごとに入れ直しが必要です。
- **Android** (8以降、arm64): `.apk` を入れます。
- **Windows** (64ビット): `setup.exe` を実行します。署名がないため警告が出ます。

## Cinnabarとの違い

上の機能のほか、名前、アイコン、アプリIDを変え、画面の文字を日本語にしています。
Modの読み込み機能は外しています。Cinnabarのプレイヤー照会サーバーには
接続せず、自動更新も行いません。Namazu Clientの不具合をCinnabarに報告しないでください。

## ライセンスとクレジット

- 元のソフトウェア: [Cinnabar](https://github.com/cinnabar-mc/cinnabar)
  ([元のREADME](README.cinnabar.md))
- ライセンス: [PolyForm Noncommercial License 1.0.0](LICENSE)
  (<https://polyformproject.org/licenses/noncommercial/1.0.0>)。**商用利用はできません。**
- 使用しているほかのソフトウェア: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)
- アーマーHUDは「uku's Armor HUD」、シュルカープレビューは「ShulkerBoxTooltip」の見た目を参考に、
  新しく書いたものです。
