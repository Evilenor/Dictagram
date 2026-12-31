<p align="center"><img src="../assets/Icon/Dictagram-256.png" width="120" alt="Dictagram icon"></p>
<h1 align="center">Dictagram</h1>
<p align="center"><b>Windows üçün məxfi, oflayn səslə yazma</b><br>Telegram-ın açıq mənbə etdiyi tanıyıcı ilə öz kompüterinizdə nitqdən mətnə.</p>
<p align="center"><a href="../README.md">English</a> · <a href="README.fa.md">فارسی</a> · <a href="README.tr.md">Türkçe</a> · <b>Azərbaycanca</b> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a> · <a href="README.zh.md">简体中文</a></p>
<p align="center">
<a href="https://github.com/Evilenor/Dictagram/releases/latest/download/Dictagram-Setup.exe"><img src="https://img.shields.io/badge/Yüklə-Windows_10%2F11-419CFF?style=for-the-badge" alt="Download Dictagram for Windows"></a>
</p>
<p align="center"><img src="../assets/screens/dictation.webp" width="780" alt="Dictagram live dictation panel typing English, then mixed Persian and English"></p>

**Right Ctrl** düyməsini basıb saxlayın, danışın, buraxın. Mətn yazdığınız yerə düşür və səsiniz kompüterdən çıxmır. Telegram istifadəçiləri və məxfiliyə önəm verən hər kəs üçün.

**Aktiv inkişaf etdirilir:** düzəlişlər, təkmilləşdirmələr və yeni imkanlar davamlı gəlir; tətbiq özünü yeniləyir.

## İmkanlar

- Tam oflayn; hesab və bulud yoxdur. İnternet yalnız modelləri yükləmək və yeniləməni yoxlamaq üçündür.
- Danışarkən canlı mətn və dilin avtomatik tanınması.
- 73 dil; fars + ingilis qarışıq nitqi dəstəklənir.
- Audio və video fayllardan mətn və altyazı (`srt`, `vtt`, `txt`, `lrc`, `json`). Nəticə xoşunuza gəlməsə, yeni parametrlərlə yenidən işə salın.
- Özü yenilənir: yeni versiya arxa fonda endirilir, qırmızı nöqtə xəbər verir, siz klikləyəndə quraşdırılıb yenidən başlayır. Əl ilə rejim də var.
- Yüngüldür; təmiz Rust ilə yazılıb.
- Yenidən dinləmək mümkün olan tarixçə (səs yalnız kompüterinizdə qalır, söndürmək olar), danışarkən digər səslərin kəsilməsi, ləğv düyməsi (`Esc`), panel və yapışdırma seçimləri.
- **Right Ctrl + ←** son diktəni olduğunuz yerə yenidən yapışdırır.
- Süni intellekt agentləri üçün əmr sətri: proqramla birlikdə quraşdırılan `dictagram-cli` və `SKILL.md` faylları oflayn transkripsiya edir və subtitr yazır.
- 73 dilin hamısında səslə durğu işarələri (standart olaraq açıq): öz dilinizdə “vergül”, “sual işarəsi”, “yeni sətir” və ya “sözü sil” deyin. **Dictation → Text → Voice commands** bölməsindən söndürə bilərsiniz. **What you can say** səhifəsi ifadələri sizin dilinizdə göstərir, **Show it as you speak** (standart olaraq açıq) isə hər əmri siz danışarkən paneldə yerinə yetirir. Bəzi dillərdə hələ bütün əmrlər yoxdur, siyahıda bu göstərilir.
- Bir kliklə süni intellekt agentləri: **AI agents** səhifəsi Dictagram-ı MCP serveri kimi Claude, Codex, Cursor, VS Code və başqalarına qoşur. Agentin hazırladığı subtitrlər saxlanılmazdan əvvəl yoxlanılır və düzəldilir.
- **Öz şriftiniz**: Roboto və Vazirmatn proqramın içindədir, ona görə latın və ərəb əlifbalı mətn hər kompüterdə eyni görünür. **Dictation → Text → Font** bölməsindən kompüterdə quraşdırılmış şrift seçə və ya TTF/OTF faylı əlavə edə bilərsiniz: yalnız öz mətnləriniz və ya bütün pəncərə üçün. Şriftin surəti parametrlərlə birlikdə saxlanılır və portativ qovluqla köçür.
- **My words**: vacib adları və “eşidilən = yazılan” düzəlişlərini birbaşa proqramın içində əlavə edin. **About** səhifəsi hər versiyada nə gəldiyini göstərir.

<p align="center"><img src="../assets/screens/settings.png" width="640" alt="Dictagram"></p>

## Aktiv inkişaf

Dictagram aktiv şəkildə inkişaf etdirilir və daim yaxşılaşacaq: hər versiyada düzəlişlər, təkmilləşdirmələr və yeni imkanlar. Yeniləmələr tətbiqin içindən gəlir.

## Gələcək imkanlar

Növbəti yeniləmələr üçün planlaşdırılıb, hələ dəqiq tarix yoxdur:

- **macOS, Linux və Android** versiyaları.
- Açıq mənbəli TinyTranslate modelləri ilə 82 dil arasında **oflayn tərcümə**: diktə, altyazı, fayl və kopyalanmış mətn, hamısı cihazınızda.
- **Fayllar üçün daha diqqətli ikinci keçid:** yenidən transkripsiya, iki nəticənin müqayisəsi və daha dəqiq mətn.

## Quraşdırma

`Dictagram-Setup.exe` faylını yükləyib işə salın. Quraşdırıcı imzalanmadığı üçün SmartScreen xəbərdarlıq edərsə, **More info → Run anyway** seçin. İlk açılışda quraşdırma pəncərəsi klaviaturalarınıza görə dil təklif edir, modelləri yükləyir və diktə etməyi göstərir.

**Portativ versiya, quraşdırmasız:** [`Dictagram-Portable.zip`](https://github.com/Evilenor/Dictagram/releases/latest/download/Dictagram-Portable.zip) faylını yükləyin, yazmaq icazəniz olan qovluğa (Sənədlər, USB yaddaş) açın və `Dictagram.exe` faylını işə salın. Parametrlər, tarixçə, səs yazıları, sözləriniz və modellər həmin qovluqda qalır, ona görə modelləri yenidən yükləmədən başqa kompüterə apara bilərsiniz. O da avtomatik yenilənir.

## İstifadə

Əlsiz rejim üçün Right Ctrl-a bir dəfə toxunun (bitirmək üçün yenə); danışmaq üçün basıb saxlayın və buraxın. Klaviaturanızda Right Ctrl yoxdursa, başqa düymə seçin. Düyməni və iş rejimini parametrlərdə dəyişə bilərsiniz.

## Dəstək

[Dəstək](https://the-evilenor.vercel.app/support) · [Website](https://the-evilenor.vercel.app) · [X](https://x.com/evilenor0) · [Telegram](https://t.me/TheEvilenor)

Yeni ideyalar xoş qarşılanır: [Issue açın](https://github.com/Evilenor/Dictagram/issues) və ya pull request göndərin.

Müstəqil layihədir, Telegram ilə bağlı deyil. Nitqin tanınması Telegram-ın işidir.

Lisenziya: [GPL-3.0-or-later](../LICENSE) · [English README](../README.md)
