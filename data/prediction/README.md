# Lay Russian language data for V10 and L2.2

Lay contributors adapted Russian training data for prefix lookup, word completion and ranking. The resulting data are available under [Creative Commons Attribution-ShareAlike 4.0 International](https://creativecommons.org/licenses/by-sa/4.0/). The Lay software has a separate license. See [LICENSE.txt](LICENSE.txt) for reuse terms and [notice.txt](notice.txt) for the short credit.

## Sources and credits

- [UD Russian GSD](https://universaldependencies.org/treebanks/ru_gsd/index.html) was annotated and converted by Google. Universal Dependencies credits Ryan McDonald, Vitaly Nikolaev and Olga Lyashevskaya. [CC BY-SA 4.0](https://github.com/UniversalDependencies/UD_Russian-GSD/blob/master/LICENSE.txt). The [source notes](https://github.com/UniversalDependencies/UD_Russian-GSD/blob/master/README.md) distinguish the annotations from rights in the underlying texts.
- [UD Russian Taiga](https://universaldependencies.org/treebanks/ru_taiga/index.html) was developed at the School of Linguistics, National Research University Higher School of Economics, Moscow. Universal Dependencies credits Olga Lyashevskaya, Olga Rudina, Natalia Vlasova and Anna Zhuravleva. The [source notes](https://github.com/UniversalDependencies/UD_Russian-Taiga/blob/master/README.md) also acknowledge Tatiana Shavrina for Taiga and GramEval-2020, Alena Fenogenova for MorphoRuEval-2017, and all contributors to those collections. [CC BY-SA 4.0](https://github.com/UniversalDependencies/UD_Russian-Taiga/blob/master/LICENSE.txt).
- The **OpenCorpora Russian morphological dictionary**, revision 417150, is credited to OpenCorpora contributors. The [pymorphy3-dicts-ru distribution](https://pypi.org/project/pymorphy3-dicts-ru/2.4.417150.4580142/) by Danylo Halaiko identifies the dictionary data as [CC BY-SA 3.0 Unported](https://creativecommons.org/licenses/by-sa/3.0/). Lay read the data using [pymorphy3 2.0.6](https://pypi.org/project/pymorphy3/2.0.6/).

## Package layout in Lay 1.0.184

The Q70 export uses compact indices for the first two suffix tables of the grammatical predictor and its resolver. It preserves the training inputs, the reachable model weights and the remaining three tables in each projection. The spelling section refers to the updated grammar digest. Restore the matching reader and model together.

## Changes made by Lay

Lay selected Russian words and lemmas from the training partitions, lowercased them and counted observations. It kept the letters е and ё distinct. Dictionary analyses supplied additional lemma candidates and inflection patterns. Lay generated word forms, merged duplicate spellings for prefix lookup, and encoded the forms, grammatical analyses and context statistics in compact tables. The ranking models use features derived from these data. The source documents and complete annotated sentences are outside this distribution.

## Build inputs

The SHA-256 digests below identify the training files and dictionary snapshot. The dictionary digest covers the sorted list of its 11 data files. For each file in filename order, write one UTF-8 line containing its lowercase SHA-256 digest, two spaces, the filename and an LF. Compute SHA-256 over all 11 lines together.

```text
0ae33a4bbda12697e2eb0a32af4971bda73af5852c8521744a974a316c02bab5  ru_gsd-ud-train.conllu
d12f8d99e1370fad142fdbd5aea387715249bc34bf5494c5d6dd63c795dfa85e  ru_taiga-ud-train-a.conllu
82c0b23692ff0ebcdb7e53d40d74396b75dc92a076e4c0a014c1f32e10cb14ac  ru_taiga-ud-train-b.conllu
9a6301fd797395b2b7c5fbc25880f445248ba04571e4cc691e38a2fd3130e738  ru_taiga-ud-train-c.conllu
6bc5c4ce2e7389f6956373c8e565ba63a3501206988dbf6b64dcb1305be79021  ru_taiga-ud-train-d.conllu
07bab379f51eafb3aedc46fd77a1a96a01d3d8931186387a373d8a6c2689b02d  ru_taiga-ud-train-e.conllu
7512d3f8438d01dcd733767e9e90044b6f89e3b0d709255b8f75652aeb9390d9  OpenCorpora 417150 dictionary file list
```

## Visible continuation and number evidence (TD-666)

Lay builds `continuation-roles-v1.lay` from the six training partitions
listed above for UD Russian GSD and Taiga. Credits and CC BY-SA 4.0
International terms for those adaptations are in [notice.txt](notice.txt).
It has no input from a user profile. The two sets represent support for
a plural genitive dependent after a governor surface and support for
a dependent lemma in that role. A role requires observations with at least
two distinct partner lemmas. Counts for the governor also reject marked
scarcity of plural dependents relative to the overall sample.

Dependent lemmas use a second distribution over all annotated genitive
nouns. A direct singular example can also block a switch between two
lemmas, regardless of the governor's inflected surface. No pair grants one.

The file contains strictly sorted 32-byte SHA-256 digests. Inputs are
zero-separated UTF-8 fields. G includes a lowercase governor surface and
its lemma, D the dependent lemma, S both lemmas in dependency order.
A governor form requires one consistent training lemma. The prediction
dictionary must agree with it. There are 1,042 governor entries, 845
dependent entries and 1,924 vetoes. Size 121,952 bytes, SHA-256
`e0c6b9e19df3e6d330bd7e3cd15b9e50c432e074481da981fd612b86f6009c07`.
See [reproduction](../../scripts/research/prediction/README.md#td-666)
for the data split and generator.
