<p align="center"><img src="../assets/Icon/Dictagram-256.png" width="120" alt="Dictagram icon"></p>
<h1 align="center">Dictagram</h1>
<p align="center"><b>كتابة صوتية خاصة دون إنترنت لنظام ويندوز</b><br>تحويل الكلام إلى نص على حاسوبك، بمحرك التعرف الذي جعله تيليغرام مفتوح المصدر.</p>
<p align="center"><a href="../README.md">English</a> · <a href="README.fa.md">فارسی</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.az.md">Azərbaycanca</a> · <a href="README.ru.md">Русский</a> · <b>العربية</b> · <a href="README.zh.md">简体中文</a></p>
<p align="center">
<a href="https://github.com/Evilenor/Dictagram/releases/latest/download/Dictagram-Setup.exe"><img src="https://img.shields.io/badge/تنزيل-Windows_10%2F11-419CFF?style=for-the-badge" alt="Download Dictagram for Windows"></a>
</p>
<p align="center"><img src="../assets/screens/dictation.webp" width="780" alt="Dictagram live dictation panel typing English, then mixed Persian and English"></p>

<div dir="rtl">

اضغط مطوّلاً على `Right Ctrl` وتحدّث ثم اترك المفتاح. يظهر النص حيث كنت تكتب ولا يغادر صوتك حاسوبك. صُنع لمستخدمي تيليغرام ولكل من تهمه الخصوصية.

**قيد التطوير المستمر:** تتوالى الإصلاحات والتحسينات والمزايا الجديدة، ويحدّث التطبيق نفسه.

## المزايا

- يعمل دون إنترنت، بلا حساب ولا سحابة. يُستخدم الإنترنت فقط لتنزيل النماذج والتحقق من التحديثات.
- نص مباشر أثناء الكلام مع اكتشاف اللغة تلقائياً.
- 73 لغة، مع دعم المزج بين الفارسية والإنجليزية.
- تحويل ملفات الصوت والفيديو إلى نص وترجمة (`srt`، `vtt`، `txt`، `lrc`، `json`). وإن لم ترضَ بالنتيجة، أعد التشغيل بإعدادات جديدة.
- يحدّث نفسه: يُنزَّل الإصدار الجديد في الخلفية، وتنبّهك نقطة حمراء، ثم يُثبَّت ويُعاد تشغيله عند النقر. يمكنك أيضًا اختيار التحديث اليدوي.
- خفيف ومكتوب بلغة Rust.
- سجل يمكن إعادة تشغيله (يبقى الصوت على جهازك فقط ويمكن إيقاف حفظه)، وكتم الأصوات الأخرى أثناء الكلام، ومفتاح للإلغاء (`Esc`)، وخيارات للوحة واللصق.
- يعيد `Right Ctrl` + `←` لصق آخر إملاء حيث أنت الآن.
- سطر أوامر لوكلاء الذكاء الاصطناعي: يُثبَّت `dictagram-cli` وملف `SKILL.md` مع البرنامج، لتفريغ الملفات وإنشاء الترجمة النصية دون إنترنت.
- علامات الترقيم بالصوت (متوقفة افتراضيًا): قل «comma» أو «new line» أو «delete word» بالإنجليزية أو الفارسية. فعّلها من **Dictation → Text**، وهناك القائمة الكاملة.
- ربط وكلاء الذكاء الاصطناعي بنقرة واحدة: صفحة **AI agents** تصل Dictagram كخادم MCP بكل من Claude وCodex وCursor وVS Code وغيرها.
- **My words**: أضف الأسماء المهمة وتصحيحات «المسموع = المكتوب» داخل التطبيق. وتعرض صفحة **About** ما أضافه كل إصدار.

<p align="center"><img src="../assets/screens/settings.png" width="640" alt="Dictagram"></p>

## تطوير مستمر

يجري تطوير Dictagram بشكل نشط وسيظل يتحسّن: إصلاحات وتحسينات ومزايا جديدة إصداراً بعد إصدار. وتصلك التحديثات من داخل التطبيق.

## ميزات قادمة

مخطط لها في التحديثات القادمة، دون مواعيد محددة بعد:

- إصدارات **macOS وLinux وAndroid**.
- **ترجمة دون اتصال** بين 82 لغة بنماذج TinyTranslate المفتوحة المصدر: ترجمة الإملاء والترجمات المصاحبة والملفات والنص المنسوخ، كل ذلك على جهازك.
- **مرور ثانٍ أدق للملفات:** إعادة التفريغ ومقارنة النتيجتين والإبقاء على النص الأدق.

## التثبيت

نزّل `Dictagram-Setup.exe` وشغّله. المثبّت غير موقّع، فإن ظهر تحذير SmartScreen اختر **More info** ثم **Run anyway**. في أول تشغيل، تقترح نافذة الإعداد لغاتٍ حسب لوحات المفاتيح لديك، وتنزّل نماذجها، ثم تشرح طريقة الإملاء.

**النسخة المحمولة، دون تثبيت:** نزّل [`Dictagram-Portable.zip`](https://github.com/Evilenor/Dictagram/releases/latest/download/Dictagram-Portable.zip)، وفكّ ضغطه في مجلد يمكنك الكتابة فيه (المستندات أو ذاكرة USB)، ثم شغّل `Dictagram.exe`. تبقى الإعدادات والسجلّ والتسجيلات وكلماتك والنماذج كلها داخل هذا المجلد، فيمكنك نقله إلى حاسوب آخر دون تنزيل النماذج من جديد. ويتحدّث تلقائيًا أيضًا.

## الاستخدام

اضغط Right Ctrl مرة واحدة للوضع الحر (ومرة أخرى للإنهاء)؛ أو اضغط مطوّلاً للتحدث ثم اترك المفتاح. إن لم تحتوِ لوحة مفاتيحك على Right Ctrl فاختر مفتاحًا آخر. يمكنك تغيير المفتاح وطريقة عمله من الإعدادات.

## الدعم

[الدعم](https://the-evilenor.vercel.app/support) · [Website](https://the-evilenor.vercel.app) · [X](https://x.com/evilenor0) · [Telegram](https://t.me/TheEvilenor)

نرحّب بالأفكار الجديدة: [افتح Issue](https://github.com/Evilenor/Dictagram/issues) أو أرسل pull request.

مشروع مستقل وغير تابع لتيليغرام. التعرف على الكلام من عمل تيليغرام.

الرخصة: [GPL-3.0-or-later](../LICENSE) · [English README](../README.md)

</div>
