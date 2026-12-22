import { displayInputBinding, type InputBinding } from "../commands";
import { useLocaleStore } from "../stores/locale";

export function useInputBindingLabel(): (binding: InputBinding) => string {
  const locale = useLocaleStore();
  return (binding) =>
    displayInputBinding(binding, {
      mod: locale.t("input.mod"),
      wheelUp: locale.t("input.wheel-up"),
      wheelDown: locale.t("input.wheel-down"),
      escape: locale.t("input.escape"),
      space: locale.t("input.space"),
      comma: locale.t("input.comma")
    });
}

