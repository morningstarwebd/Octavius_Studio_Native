import { FieldRow } from "@/components/ui/field-row";

const Volume = ({
  value,
  onChange,
}: {
  value: number;
  onChange: (v: number) => void;
}) => (
  <FieldRow
    label="Volume"
    value={value}
    min={0}
    max={100}
    step={1}
    unit="%"
    variant="compact"
    commitOnRelease
    labelWidth="w-12"
    numericWidth="w-[48px]"
    onChange={onChange}
  />
);

export default Volume;
