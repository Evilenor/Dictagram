<p align="center"><img src="../assets/Icon/Dictagram-256.png" width="120" alt="Dictagram icon"></p>
<h1 align="center">Dictagram</h1>
<p align="center"><b>Windows 上注重隐私的离线语音输入</b><br>基于 Telegram 开源的语音识别器，语音转文字全部在你的电脑上完成。</p>
<p align="center"><a href="../README.md">English</a> · <a href="README.fa.md">فارسی</a> · <a href="README.tr.md">Türkçe</a> · <a href="README.az.md">Azərbaycanca</a> · <a href="README.ru.md">Русский</a> · <a href="README.ar.md">العربية</a> · <b>简体中文</b></p>
<p align="center">
<a href="https://github.com/Evilenor/Dictagram/releases/latest/download/Dictagram-Setup.exe"><img src="https://img.shields.io/badge/下载-Windows_10%2F11-419CFF?style=for-the-badge" alt="Download Dictagram for Windows"></a>
</p>
<p align="center"><img src="../assets/screens/dictation.webp" width="780" alt="Dictagram live dictation panel typing English, then mixed Persian and English"></p>

按住**右 Ctrl** 说话，松开即可。文字会出现在你正在输入的位置，声音不会离开你的电脑。为 Telegram 用户和重视隐私的人而做。

**持续积极开发中：**修复、改进和新功能会不断推出，应用会自动更新。

## 功能

- 完全离线：无需账号，不上传云端。仅在下载模型和检查更新时联网。
- 说话时实时显示文字，并自动识别语言。
- 支持 73 种语言，包括波斯语与英语混合输入。
- 将音频和视频转为文字与字幕（`srt`、`vtt`、`txt`、`lrc`、`json`）。对结果不满意，可以换个设置重新转写。
- 自动更新：新版本在后台下载，红点提示，点击后安装并重启。也可改为手动更新。
- 纯 Rust 编写，小巧轻便。
- 可回放的历史记录（录音只保存在你的电脑上，可关闭），说话时自动静音其他声音，取消键（`Esc`），以及面板和粘贴选项。
- **右 Ctrl + ←** 在当前位置再次粘贴上一次听写的文字。
- 面向 AI 代理的命令行工具：`dictagram-cli` 和 `SKILL.md` 随程序一起安装，可离线转写文件并生成字幕。
- 全部 73 种语言的语音标点（默认开启）：用你自己的语言说出“逗号”“问号”“换行”或“删除句子”。可在 **Dictation → Text → Voice commands** 中关闭。**What you can say** 页面用你的语言列出指令；**Show it as you speak**（默认开启）会在你说话时直接在面板上执行每条指令。部分语言暂时还缺少个别指令，列表中会注明。
- 一键连接 AI 代理：**AI agents** 页面把 Dictagram 作为 MCP 服务器接入 Claude、Codex、Cursor、VS Code 等。代理生成的字幕会在保存前经过检查和修正。
- **自选字体**：内置 Roboto 和 Vazirmatn，拉丁字母与阿拉伯字母文字在任何电脑上显示一致。在 **Dictation → Text → Font** 中可选择电脑上已安装的字体，或添加 TTF/OTF 文件，仅用于你的文字或整个窗口。字体副本与设置一起保存，便携版文件夹会一并带走。
- **My words**：直接在应用内添加需要优先识别的名字和“听到 = 写成”的更正。**About** 页面可查看每个版本的新增内容。

<p align="center"><img src="../assets/screens/settings.png" width="640" alt="Dictagram"></p>

## 持续开发

Dictagram 正在积极开发中，并会不断进化：每个版本都带来修复、改进和新功能。更新直接在应用内送达。

## 即将推出

计划在后续更新中加入，具体日期尚未确定：

- **macOS、Linux 和 Android** 版本。
- 使用开源 TinyTranslate 模型在 82 种语言之间进行**离线翻译**：听写内容、字幕、文件和复制的文本，全部在本机完成。
- **文件的二次精确识别**：重新转写，比较两次结果，保留更准确的文字。

## 安装

下载并运行 `Dictagram-Setup.exe`。安装程序未签名，如出现 SmartScreen 提示，请选择 **More info → Run anyway**。首次运行时，向导会根据您的键盘布局推荐语言、下载模型，并演示如何听写。

**便携版，无需安装：**下载 [`Dictagram-Portable.zip`](https://github.com/Evilenor/Dictagram/releases/latest/download/Dictagram-Portable.zip)，解压到可写入的文件夹（如“文档”或 U 盘），运行 `Dictagram.exe`。设置、历史记录、录音、您的词语和模型都保存在该文件夹中，换到另一台电脑时无需重新下载模型。它同样会自动更新。

## 使用方法

按一下右 Ctrl 进入免提模式（再按一下结束）；按住说话，松开即可。如果键盘没有右 Ctrl，可以选择其他按键。按键和触发方式可在设置中更改。

## 支持项目

[支持项目](https://the-evilenor.vercel.app/support) · [Website](https://the-evilenor.vercel.app) · [X](https://x.com/evilenor0) · [Telegram](https://t.me/TheEvilenor)

欢迎提出新想法：请[提交 Issue](https://github.com/Evilenor/Dictagram/issues) 或发送 pull request。

本项目为独立项目，与 Telegram 无隶属关系。语音识别技术是 Telegram 的成果。

许可证: [GPL-3.0-or-later](../LICENSE) · [English README](../README.md)
