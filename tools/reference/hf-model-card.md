---
license: mit
tags:
  - onnx
  - music-source-separation
  - vocal-separation
  - mel-band-roformer
  - mdx-net
---

# riff-stem models

ONNX weights for riff-stem, a command-line tool that splits songs into vocals and instrumental. The graphs take and
return spectrograms: STFT and iSTFT are outside the graph and riff-stem computes them. riff-stem checks every
download against the size and SHA-256 pinned in its model registry.

Both models are distributed under the MIT licence. Each section names the source, the evidence for the licence and the
notices that go with the weights.

## mel-roformer-vocals

Mel-Band Roformer vocals model by Kimberley Jensen. riff-stem preset `best`.

| | |
|---|---|
| Files | `mel-roformer-vocals.fp32.onnx`, `mel-roformer-vocals.fp16.onnx` |
| Source | https://huggingface.co/KimberleyJSN/melbandroformer (`MelBandRoformer.ckpt`) |
| Licence | MIT, declared as `license: mit` in the [source model card](https://huggingface.co/KimberleyJSN/melbandroformer/blob/main/README.md). The source repository has no LICENSE file and states no copyright line |
| Changes | Both files are converted to ONNX by riff-stem from the PyTorch checkpoint; STFT outside the graph. fp16 has half-precision weights |

Notice: weights by Kimberley Jensen, released under the MIT License, text below.

```text
MIT License

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## mdx-kuielab-a-vocals

KUIELab-MDX-Net vocals model (leaderboard A) by Minseok Kim, Woosung Choi, Jaehwa Chung, Daewon Lee and Soonyoung Jung.
riff-stem preset `fast`.

| | |
|---|---|
| Files | `mdx-kuielab-a-vocals.fp32.onnx`, `mdx-kuielab-a-vocals.fp16.onnx` |
| Source | https://github.com/kuielab/mdx-net-submission (`onnx_A/vocals.onnx`, branch `master`) |
| Licence | MIT, [LICENSE of the weights repository](https://github.com/kuielab/mdx-net-submission/blob/master/LICENSE), reproduced below. The authors also publish these trained parameters (`onnx_A.zip`) under [CC-BY-4.0](https://creativecommons.org/licenses/by/4.0/) at https://zenodo.org/records/5717356 |
| Changes | `fp32` is the authors' ONNX file, unmodified apart from its file name (STFT already outside the graph). `fp16` is converted by riff-stem from that file to half-precision weights with float32 inputs and outputs |

Notice of the weights repository:

```text
MIT License

Copyright (c) 2021 AIcrowd

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

Attribution for the CC-BY-4.0 publication: "KUIELab-MDX-Net: A Two-Stream Neural Network for Music Demixing" by Minseok
Kim, Woosung Choi, Jaehwa Chung, Daewon Lee and Soonyoung Jung, https://doi.org/10.5281/zenodo.5717356, licensed under
[Creative Commons Attribution 4.0 International](https://creativecommons.org/licenses/by/4.0/). Changes are listed
above. The authors do not endorse riff-stem. The material is provided as is, without warranties, as set out in
section 5 of that licence.
