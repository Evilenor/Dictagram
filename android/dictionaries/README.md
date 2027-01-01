# Word lists

`az_50k.txt` is the list behind the Azerbaijani word suggestions: 50,000 words with how often each is used.
It is downloaded by the app, not packed into it.

Source: [LocalDoc/azerbaijani_words_frequency](https://huggingface.co/datasets/LocalDoc/azerbaijani_words_frequency)
(revision `b4bfe4808437cd341f15854a19e0e24d46152ed7`), counted from the AzTC corpus, published under the MIT license.
Rebuild it with `python tools/make_az_words.py`.

The other languages come from [FrequencyWords](https://github.com/hermitdave/FrequencyWords) by Hermit Dave
(content under CC BY-SA 4.0), counted from OpenSubtitles.
