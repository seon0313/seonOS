# seonOS 디자인

macOS 와 Material 3 의 중간 스타일 예제. 여기서 정한 값은 `theme/src/lib.rs` (seon-theme) 에 옮겨서 패널·독·설정·타이틀바에 적용한다.

| 가져온 것 | macOS | Material 3 |
|---|---|---|
| 재질 | 반투명 + 블러, 얇은 테두리, 큰 부드러운 그림자 | |
| 크기 | 본문 13, 타이틀바 40, 신호등 버튼 | |
| 색 | | 시드 색 하나 → 톤 팔레트 (primary / container / surface 단계) |
| 모양 | 창 모서리는 작게 (14) | 버튼·칩·스위치·선택 표시는 알약, 카드는 크게 (20~28) |
| 상호작용 | | 상태 레이어 (호버 8%, 누름 12%), 켜지면 커지는 스위치 손잡이 |

## 파일

```
design/
├── tokens.css       ← 색·모서리·글자·그림자. 대부분 여기만 고치면 됨 (어두운/밝은 테마)
├── components.css   버튼, 스위치, 세그먼트, 카드, 메뉴, 창 ...
├── desktop.html     데스크탑 전체 예제 (상단바+메뉴, 창 2개, 독)
├── components.html  컴포넌트 시트 (어두운 | 밝은)
├── render.js        HTML → out/*.png
└── out/             렌더된 이미지
```

## 이미지 다시 만들기

```bash
node design/render.js
```

브라우저로 `desktop.html` 을 직접 열어서 고치며 봐도 된다.
