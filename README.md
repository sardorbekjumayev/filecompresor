# File Compressor

**Rust**, **Iced (`0.10`)** va **flate2 (`1.0`)** yordamida yaratilgan zamonaviy desktop fayl siqish va ochish (Gzip `.gz`) ilovasi.

---

## Imkoniyatlar

- **Drag & Drop qo‘llab-quvvatlashi**: Faylni ilova oynasiga sudrab tashlash orqali darhol siqish yoki ochish (oynaga yaqinlashtirilganda vizual ajratib ko‘rsatish va bir nechta faylni navbat bilan qayta ishlash).
- **Qo‘lda yo‘l kiritish**: Fayl manzilini matn maydoniga kiritish yoki nusxalab joylash (`Enter` tugmasi bilan ham ishlaydi; qo‘shtirnoqlar avtomatik tozalanadi).
- **3 xil ish rejimi**:
  - `Auto` — oddiy fayllarni `.gz` formatiga siqadi, `.gz` fayllarni esa avtomatik ochadi.
  - `Compress (.gz)` — tanlangan faylni `.gz` arxiviga siqadi.
  - `Decompress (.gz)` — `.gz` faylni asl holatiga ochadi.
- **Siqish darajalari**: `Fast`, `Balanced` va `Best`.
- **Qotmaydigan UI**: Siqish va ochish amallari fon oqimida (`Command::perform` + `std::thread::spawn`) bajariladi, katta fayllarda ham interfeys muzlab qolmaydi.
- **Xavfsiz saqlash**:
  - Maqsadli fayl allaqachon mavjud bo‘lsa, ustiga yozib yubormasdan noyob nom yaratadi (masalan, `file (1).gz`).
  - Papka yoki mavjud bo‘lmagan fayllar uchun tushunarli xato xabari chiqaradi.
  - Xatolik yuz berganda yarim yozilgan fayllarni avtomatik tozalaydi.
- **Tema va Tarix**: `Dark Mode` / `Light Mode` almashtirish hamda bajarilgan amallar tarixi (asl va yakuniy hajm, necha foizga kamaygani va saqlangan manzil).

---

## Texnologiyalar

| Texnologiya | Versiya | Vazifasi |
| --- | --- | --- |
| Rust (Edition 2024) | — | Asosiy dasturlash tili |
| `iced` (`tokio` feature) | `0.10` | Kross-platforma GUI interfeysi |
| `flate2` | `1.0` | Gzip oqimli siqish va ochish |

---

## Loyiha tuzilishi

```text
filecompresor/
├── Cargo.toml
├── Cargo.lock
├── README.md
└── src/
    ├── main.rs        # Iced Application, UI, event subscription va fon navbati
    └── compressor.rs  # Gzip siqish/ochish mantiqi, formatlash va unit-testlar
```

---

## Ishga tushirish

Talablar: **Rust** va **Cargo** o‘rnatilgan bo‘lishi kerak.

```bash
# Loyihani kompilyatsiya qilish va ishga tushirish
cargo run

# Release rejimida tezroq versiyasini yig‘ish
cargo build --release
```

---

## Testlar va tekshiruvlar

```bash
# Unit-testlarni ishga tushirish
cargo test

# Clippy orqali kod sifatini tekshirish
cargo clippy --all-targets -- -D warnings
```

`src/compressor.rs` ichida siqish/ochish (`round-trip`), mavjud fayl ustiga yozmaslik, noto‘g‘ri/buzilgan `.gz` fayllarni tozalash, papka va topilmagan fayl xatolarini tekshiruvchi unit-testlar mavjud.

---

## Foydalanish tartibi

1. `cargo run` orqali ilovani oching.
2. Kerakli **Mode** (`Auto`, `Compress (.gz)`, `Decompress (.gz)`) va **Level** (`Fast`, `Balanced`, `Best`) ni tanlang.
3. Faylni oyna markazidagi hududga tashlang (**Drag & Drop**) yoki pastki maydonga fayl yo‘lini kiritib **Run** tugmasini bosing.
4. Natija status panelida va **Recent Activity** ro‘yxatida ko‘rinadi; yaratilgan fayl asl fayl bilan bir papkada saqlanadi.
