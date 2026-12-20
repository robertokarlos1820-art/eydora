# Текущая задача

Выполнено:
- PRE-002 — определение конфигурации целевого ноутбука.
- PROTO-A-CODE — создан Cargo Workspace (5 крейтов), код Прототипа A на Bevy 0.15.3 и GitHub Actions workflow `.github/workflows/build-windows.yml`.

Текущий шаг (PROTO-A-BUILD):
1. Создать публичный репозиторий на GitHub и запушить проект (`git init`, `git add`, `git commit`, `git push`).
2. Дождаться завершения workflow `EYDORA Cloud Build (Windows + Headless Tests)` в GitHub Actions.
3. Скачать артефакт `eydora-prototype-a-windows`, запустить `run_dx12.bat` (и при необходимости `run_vulkan.bat` / `run_opengl.bat`).
4. Замерить реальные FPS, время кадра и RAM на группах 0 / 10 / 20 / 40 / 80 юнитов (с LOD и без, с тенями и без) и записать результаты.

Остаётся открытой:
- PRE-001 — независимый аудит утверждённой концепции по `14_AGENT_PROMPTS/ASTRA_6_3_REVIEW.md`.
