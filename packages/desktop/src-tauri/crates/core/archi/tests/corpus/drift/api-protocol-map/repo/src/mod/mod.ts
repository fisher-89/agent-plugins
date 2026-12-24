import type * as apiGen from "./mod.i";

widget satisfies typeof apiGen.widget;

export const Widget: typeof apiGen.Widget = class {
  public id = "";
};

export function widget(): void {}
