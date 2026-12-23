# A document

A fence of another language, then one of spec-lang:

```ts
const rule = 1;
```

```slg
@why("a {brace}")
rule up(n: Int) = { total = total + n; }
```

- in a list, with an attribute:

  ~~~SLG title="up.slg"
  law l = a <= b;
  ~~~

Text goes on: rule up(n: Int). And `rule` is a word.

```slgx
rule up() = { }
```
