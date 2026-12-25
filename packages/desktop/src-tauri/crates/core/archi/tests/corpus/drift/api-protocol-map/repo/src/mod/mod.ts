import type * as _api from "./mod.i";

widget satisfies typeof _api.widget;

export const Widget: typeof _api.Widget = class {
  public id = "";
};

export function widget(): void {}
