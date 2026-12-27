import { Text, View, type JSX } from "nsh";
import { Button, Input, Switch } from "nsh/base";
import { accent } from "../../ui/accent";

/** Settings that belong together, on a card. */
export function Group(props: { title?: string; note?: string; children: JSX.Element }) {
  return (
    <View class="gap-1.5">
      {props.title && <Text class="px-3 text-xs font-semibold text-muted-foreground">{props.title}</Text>}
      <View
        class="border border-border bg-card px-4"
        style={{ borderRadius: 14, borderCurve: "continuous", overflow: "hidden" }}
      >
        {props.children}
      </View>
      {props.note && <Text class="px-3 text-xs leading-5 text-muted-foreground">{props.note}</Text>}
    </View>
  );
}

/** One setting: its name and its control. The first of a card has no line
 * above it. */
export function Row(props: { label: string; isFirst?: boolean; children: JSX.Element }) {
  return (
    <View class={`min-h-11 flex-row items-center gap-3 py-2 ${props.isFirst ? "" : "border-t border-border"}`}>
      <Text class="text-sm text-foreground">{props.label}</Text>
      <View class="flex-1 flex-row items-center justify-end gap-2">{props.children}</View>
    </View>
  );
}

export function ToggleRow(props: {
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  testID?: string;
  isFirst?: boolean;
}) {
  return (
    <Row label={props.label} isFirst={props.isFirst}>
      <Switch
        testID={props.testID}
        accessibilityLabel={props.label}
        checked={props.checked}
        onChange={({ checked }) => props.onChange(checked)}
        trackClass="h-6 w-10 justify-center rounded-full p-0.5"
        trackStyle={{ backgroundColor: props.checked ? accent() : "#78788052" }}
        thumbClass="size-5 rounded-full bg-white shadow-sm transition-transform checked:translate-x-4"
      />
    </Row>
  );
}

export function TextRow(props: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  placeholder?: string;
  masked?: boolean;
  testID?: string;
  isFirst?: boolean;
}) {
  return (
    <Row label={props.label} isFirst={props.isFirst}>
      <Input
        testID={props.testID}
        accessibilityLabel={props.label}
        value={props.value}
        onChange={({ value }) => props.onChange(value)}
        placeholder={props.placeholder}
        masked={props.masked}
        autoCapitalize="none"
        autoCorrect={false}
        class="flex-1 text-right text-sm text-muted-foreground focus:text-foreground"
      />
    </Row>
  );
}

export function PushButton(props: { label: string; onPress: () => void; disabled?: boolean; testID?: string }) {
  return (
    <Button
      testID={props.testID}
      disabled={props.disabled}
      onPress={props.onPress}
      class="rounded-full bg-foreground/10 px-3 py-1 hover:bg-foreground/15 disabled:opacity-40"
    >
      <Text class="text-xs font-medium text-foreground">{props.label}</Text>
    </Button>
  );
}
