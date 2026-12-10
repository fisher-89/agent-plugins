# App.Mod

## 职能

契约判据语料的被测元素：公共 class `Widget` 的契约在案，代码缺 `impl WidgetProtocol for
Widget`。

## 操作

### Widget

class 契约：状态字段 `kind`、构造入口 `new`、静态 `build` 与方法 `label`。实现写在
`impl WidgetProtocol for Widget`；成员缺失 / 签名不符由编译器报。
