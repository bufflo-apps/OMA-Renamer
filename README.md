# OMA-Renamer

Batch file renaming (OneMoreApp). Advanced Renamer-style screen, core features first.


## v2 (2026-12-23) — common progress status

- Rename/undo popup: % + done/total + current name + elapsed time, Done ✔ / Error title with Close button. A backend failure now shows an error instead of leaving the popup stuck.
- Adding files/folders (folder scan) shows the common status window and a completion/error notice.
- Screen, rules and features unchanged from v1. Bottom `omarenamer-v3 · v0.3.0`. Build v2 only.
## Features (v1)

- Add files/folders by path or drag & drop, optional include-subfolders
- Rules: prefix/suffix, find & replace, numbering (digits/start/step/position/separator),
  date from modified time (format/position/separator), case (lower/upper/title), extension change
- Live preview: original name → new name, conflicts (duplicate target / target exists) highlighted
- Rename runs only when you press the button; conflicts and unchanged items are skipped
- Progress popup while renaming, undo of the last batch
- 10 themes, English default / Korean saved

## Build

```bash
./build-appimage.sh --install-deps --install
```

Settings and the undo log live in `~/.local/share/omarenamer/`.

---

# OMA-Renamer (한국어)

일괄 이름변경 프로그램이에요. Advanced Renamer 화면 기준으로 핵심 기능부터 만들었어요.

- 파일/폴더 추가(경로 입력·드래그앤드롭, 하위 폴더 포함 옵션)
- 규칙: 앞/뒤 붙이기, 찾기·바꾸기, 번호 붙이기(자리수/시작/증가/위치/구분자),
  날짜 붙이기(수정일 기준), 대소문자, 확장자 변경
- 미리보기: 원래 이름 → 새 이름, 충돌 표시
- 실행 버튼으로만 변경, 충돌·변경 없음 항목은 건너뜀
- 진행 팝업, 마지막 작업 되돌리기
- 테마 10색, 영어 기본/한국어 저장

빌드: `./build-appimage.sh --install-deps --install`
