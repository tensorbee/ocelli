import * as Select from "@radix-ui/react-select";
import React, { useLayoutEffect, useRef, useState } from "react";
import { createRoot, type Root } from "react-dom/client";

type PickerProps = {
  options: { value: string; label: string; disabled: boolean }[];
  selectedValue: string | undefined;
  name: string | undefined;
  sentence: string | undefined;
  disabled: boolean;
  pickerFor: string;
  blurAfterPointer: boolean;
  portal: Element;
  mount: () => () => void;
  choose: (value: string) => void;
};

// Radix reserves the empty string for an unselected picker. Compare also
// offers an explicit empty choice, so each actual option has a prefix.
const OPTION_PREFIX = "option:";

function Picker({ options, selectedValue, name, sentence, disabled, pickerFor, blurAfterPointer, portal, mount, choose }: PickerProps) {
  const [open, setOpen] = useState(false);
  const pointerChoice = useRef(false);
  const returnFocus = useRef(true);
  useLayoutEffect(mount, [mount]);
  useLayoutEffect(() => {
    const close = () => setOpen(false);
    document.addEventListener("fullscreenchange", close);
    return () => document.removeEventListener("fullscreenchange", close);
  }, []);

  return (
    <Select.Root
      open={open}
      onOpenChange={setOpen}
      value={selectedValue === undefined ? "" : OPTION_PREFIX + selectedValue}
      disabled={disabled}
      onValueChange={(next) => {
        returnFocus.current = !pointerChoice.current || !blurAfterPointer;
        choose(next.slice(OPTION_PREFIX.length));
      }}
    >
      <Select.Trigger
        className="viewer-select-trigger"
        aria-label={name}
        data-sentence={sentence}
        data-picker-for={pickerFor}
        onKeyDown={() => { pointerChoice.current = false; }}
        onPointerDown={() => { pointerChoice.current = true; }}
      >
        <span className="viewer-select-value"><Select.Value placeholder="Choose an option" /></span>
        <Select.Icon className="viewer-select-chevron" aria-hidden="true" />
      </Select.Trigger>
      <Select.Portal container={portal}>
        <Select.Content
          className="viewer-select-content"
          position="popper"
          sideOffset={4}
          collisionPadding={8}
          onKeyDown={() => { pointerChoice.current = false; }}
          onPointerDown={() => { pointerChoice.current = true; }}
          onCloseAutoFocus={(event) => {
            if (!returnFocus.current) event.preventDefault();
            returnFocus.current = true;
          }}
        >
          <Select.ScrollUpButton className="viewer-select-scroll" aria-hidden="true">▴</Select.ScrollUpButton>
          <Select.Viewport>
            {options.map((option) => (
              <Select.Item
                className="viewer-select-option"
                key={option.value}
                value={OPTION_PREFIX + option.value}
                disabled={option.disabled}
                data-option-value={option.value}
              >
                <Select.ItemText>{option.label}</Select.ItemText>
                <Select.ItemIndicator className="viewer-select-check" aria-hidden="true">✓</Select.ItemIndicator>
              </Select.Item>
            ))}
          </Select.Viewport>
          <Select.ScrollDownButton className="viewer-select-scroll" aria-hidden="true">▾</Select.ScrollDownButton>
        </Select.Content>
      </Select.Portal>
    </Select.Root>
  );
}

class ViewerSelect extends HTMLElement {
  private root: Root | undefined;
  private observer: MutationObserver | undefined;

  connectedCallback() {
    // A template clone already has its options. A parsed element can connect
    // before the parser has appended its children.
    queueMicrotask(() => {
      if (!this.isConnected || this.root) return;
      const source = this.querySelector("select");
      if (!source) return;
      const host = document.createElement("span");
      host.className = "viewer-select-host";
      this.prepend(host);
      const root = createRoot(host);
      this.root = root;
      const mount = () => {
        source.hidden = true;
        return () => { source.hidden = false; };
      };
      const choose = (value: string) => {
        source.value = value;
        source.dispatchEvent(new Event("input", { bubbles: true }));
        source.dispatchEvent(new Event("change", { bubbles: true }));
        refresh();
      };
      const refresh = () => root.render(
        <Picker
          options={Array.from(source.options, ({ value, label, disabled }) => ({ value, label, disabled }))}
          selectedValue={source.selectedIndex < 0 ? undefined : source.value}
          disabled={source.disabled || source.options.length === 0}
          name={source.getAttribute("aria-label") ?? undefined}
          sentence={source.dataset.sentence}
          pickerFor={source.id || source.className}
          blurAfterPointer={source.hasAttribute("data-blur-after-pointer")}
          portal={this.closest("dialog")
            ?? (document.fullscreenElement?.contains(this) ? document.fullscreenElement : document.body)}
          mount={mount}
          choose={choose}
        />,
      );
      this.observer = new MutationObserver(refresh);
      this.observer.observe(source, {
        subtree: true,
        childList: true,
        characterData: true,
        attributes: true,
        attributeFilter: ["disabled", "label", "selected", "value", "aria-label", "data-sentence"],
      });
      this.addEventListener("viewer-select-sync", refresh, { signal: this.connection.signal });
      document.addEventListener("fullscreenchange", refresh, { signal: this.connection.signal });
      refresh();
    });
  }

  private connection = new AbortController();

  disconnectedCallback() {
    this.connection.abort();
    this.connection = new AbortController();
    this.observer?.disconnect();
    this.observer = undefined;
    const root = this.root;
    this.root = undefined;
    const host = this.firstElementChild;
    if (root) {
      root.unmount();
      host?.remove();
    }
  }
}

customElements.define("viewer-select", ViewerSelect);
