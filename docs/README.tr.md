<p align="center"><img src="../assets/Icon/Dictagram-256.png" width="120" alt="Dictagram icon"></p>
<h1 align="center">Dictagram</h1>
<p align="center"><b>Windows için gizli, çevrimdışı sesle yazma</b><br>Telegram’ın açık kaynak yaptığı tanıyıcıyla, kendi bilgisayarınızda konuşmadan metne.</p>
<p align="center"><a href="../README.md">English</a> · <a href="README.fa.md">فارسی</a> · <b>Türkçe</b> · <a href="README.az.md">Azərbaycanca</a> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a> · <a href="README.zh.md">简体中文</a></p>
<p align="center">
<a href="https://github.com/Evilenor/Dictagram/releases/latest/download/Dictagram-Setup.exe"><img src="https://img.shields.io/badge/İndir-Windows_10%2F11-419CFF?style=for-the-badge" alt="Download Dictagram for Windows"></a>
</p>
<p align="center"><img src="../assets/screens/dictation.webp" width="780" alt="Dictagram live dictation panel typing English, then mixed Persian and English"></p>

**Right Ctrl** tuşunu basılı tutun, konuşun, bırakın. Metin yazdığınız yere gelir ve sesiniz bilgisayarınızdan çıkmaz. Telegram kullanıcıları ve gizliliğine önem veren herkes için.

**Aktif olarak geliştiriliyor:** düzeltmeler, iyileştirmeler ve yeni özellikler gelmeye devam ediyor; uygulama kendini günceller.

## Özellikler

- Tamamen çevrimdışı; hesap ve bulut yok. İnternet yalnızca model indirmek ve güncelleme denetlemek için kullanılır.
- Konuşurken canlı metin ve otomatik dil algılama.
- 73 dil; Farsça + İngilizce karışık konuşma desteklenir.
- Ses ve video dosyalarından metin ve altyazı (`srt`, `vtt`, `txt`, `lrc`, `json`). Sonucu beğenmezseniz yeni ayarlarla yeniden çalıştırın.
- Kendini günceller: yeni sürüm arka planda iner, kırmızı bir nokta haber verir, tıkladığınızda kurulup yeniden başlar. Elle güncelleme de seçilebilir.
- Hafif; saf Rust ile yazıldı.
- Yeniden dinlenebilen geçmiş (ses yalnızca bilgisayarınızda kalır, kapatılabilir), konuşurken diğer seslerin kapatılması, iptal tuşu (`Esc`), panel ve yapıştırma seçenekleri.
- **Right Ctrl + ←** son dikteyi bulunduğunuz yere yeniden yapıştırır.
- Yapay zekâ ajanları için komut satırı: programla birlikte kurulan `dictagram-cli` ve `SKILL.md`, dosyaları çevrimdışı çözümler ve altyazı yazar.
- 73 dilin tamamında sesli noktalama (varsayılan olarak açık): kendi dilinizde “virgül”, “soru işareti”, “yeni satır” veya “kelimeyi sil” deyin. **Dictation → Text → Voice commands** altından kapatabilirsiniz. **What you can say** sayfası ifadeleri sizin dilinizde gösterir; **Show it as you speak** (varsayılan olarak açık) ise her komutu siz konuşurken panelde uygular. Bazı dillerde henüz tüm komutlar yok, listede bu belirtilir.
- Tek tıkla yapay zekâ ajanları: **AI agents** sayfası Dictagram’ı MCP sunucusu olarak Claude, Codex, Cursor, VS Code ve diğerlerine bağlar. Ajanın hazırladığı altyazılar kaydedilmeden önce gözden geçirilip düzeltilir.
- **Kendi yazı tipiniz**: Roboto ve Vazirmatn programın içinde gelir; Latin ve Arap alfabesindeki metin her bilgisayarda aynı görünür. **Dictation → Text → Font** altından bilgisayarınızda yüklü bir yazı tipini seçebilir veya TTF/OTF dosyası ekleyebilirsiniz: yalnızca kendi metinleriniz ya da tüm pencere için. Bir kopyası ayarlarınızla birlikte saklanır, taşınabilir klasörle de gider.
- **My words**: önem verdiğiniz adları ve “duyulan = yazılan” düzeltmelerini uygulamanın içinde ekleyin. **About** sayfası her sürümde neler geldiğini gösterir.

<p align="center"><img src="../assets/screens/settings.png" width="640" alt="Dictagram"></p>

## Aktif geliştirme

Dictagram aktif olarak geliştiriliyor ve ilerlemeye devam edecek: her sürümde düzeltmeler, iyileştirmeler ve yeni özellikler. Güncellemeler uygulamanın içinden gelir.

## Gelecek özellikler

Sonraki güncellemeler için planlandı, henüz kesin tarih yok:

- **macOS, Linux ve Android** sürümleri.
- Açık kaynaklı TinyTranslate modelleriyle 82 dil arasında **çevrimdışı çeviri**: dikte, altyazı, dosya ve kopyalanan metin, hepsi cihazınızda.
- **Dosyalar için daha dikkatli ikinci geçiş:** yeniden çözümle, iki sonucu karşılaştır ve daha doğru olanı al.

## Kurulum

`Dictagram-Setup.exe` dosyasını indirip çalıştırın. Kurulum dosyası imzasız olduğu için SmartScreen uyarırsa **More info → Run anyway** seçin. İlk açılışta kurulum penceresi klavyelerinize göre dil önerir, modelleri indirir ve nasıl dikte edileceğini gösterir.

**Taşınabilir sürüm, kurulumsuz:** [`Dictagram-Portable.zip`](https://github.com/Evilenor/Dictagram/releases/latest/download/Dictagram-Portable.zip) dosyasını indirin, yazma izniniz olan bir klasöre (Belgeler, USB bellek) çıkarın ve `Dictagram.exe` dosyasını çalıştırın. Ayarlar, geçmiş, ses kayıtları, sözcükleriniz ve modeller o klasörde kalır; modelleri yeniden indirmeden başka bir bilgisayara taşıyabilirsiniz. O da kendini günceller.

## Kullanım

Eller serbest için Right Ctrl’e bir kez dokunun (bitirmek için tekrar); konuşmak için basılı tutup bırakın. Klavyenizde Right Ctrl yoksa başka bir tuş seçin. Tuşu ve çalışma şeklini ayarlardan değiştirebilirsiniz.

## Destek

[Destek](https://the-evilenor.vercel.app/support) · [Website](https://the-evilenor.vercel.app) · [X](https://x.com/evilenor0) · [Telegram](https://t.me/TheEvilenor)

Yeni fikirlere açığız: bir [Issue açın](https://github.com/Evilenor/Dictagram/issues) ya da pull request gönderin.

Bağımsız bir projedir, Telegram ile bağlantılı değildir. Konuşma tanıma Telegram’ın çalışmasıdır.

Lisans: [GPL-3.0-or-later](../LICENSE) · [English README](../README.md)
