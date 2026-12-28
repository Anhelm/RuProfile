# RuProfile

[English](#english) · [Русский](#русский)

A client-side mod for **Horizon** (Minecraft: Java Edition 26.4.1 in Rust) that
replaces the character/inventory window (the `E` key) with a reworked layout:
the character preview, the equipment slots, the full inventory — and a tab
strip with reserved space for future tabs.

- Reference layout: the classic vanilla-inventory-with-sidebar style.
- Everything you click still runs through the real player menu, so drag,
  shift-click, number keys and server corrections behave exactly as vanilla.

## English

### What you get (v1)

* **Character preview** — the live player model in a picture-in-picture box,
  following the mouse exactly like vanilla's inventory render.
* **Equipment slots** — head, chest, legs, feet and the offhand, click-to-swap.
* **The inventory** — the 9×3 main grid and the hotbar, with count/damage
  decorations, vanilla tooltips and the carried stack at the cursor.
* **Tab strip** — the active `Inventory` tab plus three reserved tabs
  (`•`) for future versions (quests, skills, cosmetics…). The layout reserves
  the space so new tabs drop in without a re-layout.

### How it works

* `screen_opening` answers the game's `setScreen(inventory)` with
  `ModScreen` when the player's own inventory opens — container screens, the
  creative screen and stations are untouched.
* Input hooks (mouse press/release, keys) translate clicks into real menu
  actions (`Pickup`, `QuickMove`, `Swap`) and submit them through the player
  menu on the next tick (the screen input hooks hand out a read-only host).
* Pressing `E` on the screen closes it, like vanilla.

### Known limits (v1)

* The 2×2 crafting grid is not shown (the crafting table works as always).
* Drag-splitting a carried stack across slots and `Q`-throw are v2.
* Reserved tabs do nothing yet.

### Install

Drop `ruprofile-0.1.0.hmod` into the client's `mods/` folder. Nothing to
configure, no server-side part, no permissions (it is a client UI).

### Build

```sh
node tools/fetch-sdk.js          # downloads the pinned SDK into .horizon/sdk
cargo test                       # layout unit tests
cargo build                      # the crate the launcher compiles
```

## Русский

Клиентский мод для **Horizon**: полностью переработанное окно персонажа
(клавиша `E`/`У`) — превью персонажа, слоты экипировки, весь инвентарь и полоса
вкладок с запасом места под будущие версии.

### Что внутри (v1)

* **Превью персонажа** — живая модель игрока в рамке, следит за мышью как
  в ванильном инвентаре.
* **Слоты экипировки** — шлем, нагрудник, штаны, ботинки и вторая рука,
  меняются кликом.
* **Инвентарь** — сетка 9×3 и хотбар, с количеством, прочностью, ванильными
  подсказками и предметом «в руке» (курсором).
* **Полоса вкладок** — активная вкладка «Inventory» и три зарезервированные
  (`•`) под будущие версии (квесты, навыки, косметика…). Место уже оставлено —
  новые вкладки добавляются без переработки раскладки.

### Как это работает

* `screen_opening` перехватывает открытие собственного инвентаря игрока и
  показывает экран мода; сундуки, верстаки и прочие контейнеры работают как
  раньше.
* Хуки ввода превращают клики в настоящие действия меню (`Pickup`,
  `QuickMove`, `Swap`) и отправляют их через меню игрока на следующем тике —
  сервер видит обычные клики по контейнеру.
* `E` на экране закрывает его, как в ванили.

### Ограничения (v1)

* Сетка крафта 2×2 не показана (верстак работает как всегда).
* Размазывание стопки перетаскиванием и выброс `Q` — в v2.
* Зарезервированные вкладки пока ничего не делают.

### Установка

Положите `ruprofile-0.1.0.hmod` в папку `mods/` клиента. Настройка не нужна,
серверная часть и пермишены не требуются (это клиентский интерфейс).

### Сборка

```sh
node tools/fetch-sdk.js          # скачает пиннед SDK в .horizon/sdk
cargo test                       # тесты раскладки
cargo build                      # крейт для сборки лаунчером
```

## Credits

* [Horizon](https://playhorizon.dev/) — the game and its mod API.
* Layout inspired by the classic vanilla-inventory UI.

## License

MIT — see [LICENSE](LICENSE).
