# 원티드 산스

[Wanted Sans](https://github.com/wanteddev/wanted-sans) 가변 글꼴(`WantedSansVariable.ttf`)에서 네 굵기를 뽑은 파일. SIL OFL 1.1 (`OFL.txt`).

| 파일 | 실제 굵기 | 앱에서 부르는 이름 | 쓰는 곳 |
|---|---|---|---|
| Regular | 450 | Normal (400) | 본문 |
| Medium | 550 | Medium (500) | 이름, 고르지 않은 항목 |
| SemiBold | 650 | Semibold (600) | 버튼, 고른 항목 |
| Bold | 750 | Bold (700) | 제목 |

iced 는 100 단위 굵기 이름만 받아서, 획은 50 두껍게 뽑고 이름(`usWeightClass`)은 표준 값으로 적었다.

```python
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
f = instancer.instantiateVariableFont(TTFont("WantedSansVariable.ttf"), {"wght": 450})
f["OS/2"].usWeightClass = 400   # 그리고 name 표의 가족 이름을 "Wanted Sans" 로
f.save("WantedSans-Regular.ttf")
```
