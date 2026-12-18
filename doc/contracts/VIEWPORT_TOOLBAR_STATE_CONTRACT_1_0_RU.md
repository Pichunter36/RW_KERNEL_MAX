# RW_KERNEL_MAX 0.8 — Viewport Toolbar / State Contract 1.0

**Актуально:** R8-RC32 / II3-TOOLBAR. **Стиль:** Quiet Industrial; минимальная площадь панели, SVG без декоративного шума, выбранное действие выделяется спокойным серым фоном и более светлым glyph. Не использовать нижние цветные полосы, рамки групп и тексты-заменители неработающих действий.

## 1. Владение и маршруты

`app.js (composition root)` → `ViewportGateway.presentation.toolbar` → `ApplicationViewportController` → **единственный активный** `RW_KERNEL_GPU Wry provider`. UI-кнопки и физические горячие клавиши вызывают те же методы toolbar. `mode`, `gridVisible`, `supportedModes` всегда читаются из статуса **активного** native provider; CSS и `state.view` не являются источниками истины. Неподдерживаемый режим отключается; при ошибке native нет скрытого запуска WebGL/DXR. `CAD UID` и документный Undo остаются в RW_KERNEL, toolbar не изменяет Document.

`ViewportGateway` владеет временными настройками взаимодействия (`Snap OFF/STEP/GRID`, CAD Snap, `OBJ/FACE/EDGE`, World/Local, pivot, проекция). Эти настройки передаются текущему input adapter `viewport3d` и не создают отдельный scene graph. `mode`, `gridVisible`, `snapMode`, `space` имеют безопасное версионированное локальное сохранение; при запуске native неподдерживаемые сохранённые modes заменяются на Solid. Это **пользовательские UI-предпочтения**, не авторские данные документа.

## 2. Ревизия команд верхней панели

| Семейство | Доступно в панели | Привязка | Статус |
|---|---|---|---|
| Основные инструменты | Select / Move / Rotate / Scale / Direct | Q/W/E/R/D | Рабочие, вызывают ToolRegistry |
| CAD выбор | Object / Face / Edge | Стабильные CAD UID | Работают в native, иначе FACE/EDGE disabled |
| GPU-режимы на панели | Solid / Solid + Crease / Hidden Line / X-Ray / Clay | 1 / 5 / 6 / 7 / 9 | Реальные provider modes |
| GPU-режимы в меню «…» | Wire / Depth / Solid + Triangle Wire / Ghost | 2 / 3 / 4 / 8 | Реальные provider modes, доступны без визуального засорения панели |
| Scene Grid | Иконка сетки | G | Отдельное состояние, не влияет на Snap |
| Step/Grid Snap | Иконка магнита | OFF → STEP → GRID | Рабочее взаимодействие; не CAD Snap |
| CAD Snap | Иконка магнита с центром | Toggle | Текущий ограниченный Pivot→CAD Point; будущий From→To не имитируется |
| Оси | Одна кнопка World/Local | Toggle | Действительно меняет transform handles |
| Pivot | Одна кнопка Object/Origin | Toggle | Действительно меняет transform pivot |
| Камера | Иконка камеры + компактное меню | Perspective, Front, Back, Left, Right, Top | Рабочие пресеты |
| Проекция | Одна иконка | Orthographic/Perspective | Реальное изменение камеры и native frame |
| Construction | Иконка графа | Открыть Construction Graph | Рабочая |

Все кнопки и пункты меню имеют `title`, `aria-label`, `aria-pressed` / `aria-checked`; доступность выводится из provider status. Если viewport ещё не запущен, GPU modes и Grid не должны выглядеть доступными.

## 3. Удалено из верхнего Chrome (не удалено из project history)

- Устаревшие `[data-viewport-mode]` WebGL-режимы `solid_bound`, `bound` и old `ghost`: они показывали ложную активность рядом с реальным native mode. Native `solid-feature` — не синоним triangle-wire.
- `REALTIME/NATIVE GPU` как ручное переключение двух renderer в одном рабочем окне; selection provider уже находится в Composition Root. Compatibility — явный диагностический запуск, не кнопка переключения.
- `DXR AUTO`: только исторический comparison viewport, не настройка активного native raster; Quality/AA/Beauty переносятся в II4-GPU-SETTINGS после готовности capabilities.
- Ложные глобальные `Open/Save/Settings` в Chrome: оставлены только реальные New/Undo/Redo. Истинный project file IO требует отдельного интегрированного workflow.
- Кнопка Preview Material/Lighting как якобы native appearance: текущие preview stores не равны материалам RW_KERNEL_GPU. Вернуть native appearance только после II4.
- Шесть постоянно видимых floating camera view buttons: их заменяет один пункт камеры в верхней панели; индикатор осей в углу viewport остаётся.

## 4. Не добавлять до готовности backend

`Overlay visibility`, `GPU Quality`, `PBR/Beauty`, `OIT`, `Section`, `Material AA`, `device diagnostics` не появляются как работающие toggle, пока их контракт/renderer capability и QA не реализованы. II4 Materials/Lighting и II4-GPU-SETTINGS закрывают остальные настройки. CAD Snap From→To и Contact Move — отдельный backlog, не блокирующий II4/II8.

## 5. Acceptance

- Clicking mode и pressing physical Digit1–Digit9/Numpad1–Numpad9 дают один и тот же `ViewportGateway` state и фактический native frame.
- `G` при RU/EN синхронно изменяет Grid button и native frame, не меняя Snap/CAD Snap.
- Переключение `OBJ/FACE/EDGE`, CAD Snap, OFF/STEP/GRID, World/Local, pivot и camera projection работает без двойных слушателей. CAD snap не блокируется Grid OFF.
- Состояние кнопки отражает активный provider; startup/capability failure disables controls и не запускает silent legacy renderer.
- Persisted mode проверяется против объявленных `viewModes`, fallback только на **mode Solid внутри того же native provider**. Не заменять renderer.
- Листание узкого toolbar сохраняет доступ ко всем действиям; меню выводятся выше viewport, с `Escape` и закрытием при клике вне.
- Полный source preflight + Windows Rust/Cargo + D3D12 real GPU + GUI 1080p/4K/DPI — независимые gates.


## Уточнение RC33 — визуальные семейства и навигация

Действуют два нормативных дополнения: Toolbar Visual Language 1.0 (принципы встроены в Quiet Industrial UI) и [Orientation Navigator 1.0](../guides/ORIENTATION_NAVIGATOR_1_0_RU.md). Группа Selection Level визуально отлична от Display Modes; единственный тонкий разделитель допускается между ними. Старое меню Camera Views удалено из верхнего тулбара; единственное постоянно видимое действие камеры здесь — переключение Perspective/Ortho. Standard views `front/back/left/right/top/bottom` выбираются нижним правым Orientation Navigator через `ViewportGateway.presentation.toolbar.setCameraView`. Все эти preset-направления задают orthographic проекцию.
