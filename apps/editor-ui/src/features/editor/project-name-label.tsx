export function ProjectNameLabel({ name }: { name: string }) {
	return (
		<div
			className="max-w-[140px] truncate text-[11px] text-muted-foreground"
			title={name}
			data-project-name=""
		>
			{name}
		</div>
	);
}
