import { FieldRow } from "@/components/ui/field-row";

const Blur = ({
  value,
  onChange,
}: {
  value: number;
  onChange: (v: number) => void;
}) => (
  <FieldRow
    label="Blur"
    value={value}
    min={0}
    max={100}
    step={1}
    unit="px"
    variant="spread"
    commitOnRelease
    onChange={onChange}
  />
);

export default Blur;
