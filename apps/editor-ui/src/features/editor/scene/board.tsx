const SceneBoard = ({
	size,
	children,
}: {
	size: { width: number; height: number };
	children: React.ReactNode;
}) => {
	return (
		<div
			id="artboard"
			style={{
				width: size.width,
				height: size.height,
			}}
			className="pointer-events-auto relative"
		>
			<div
				style={{
					width: size.width,
					height: size.height,
				}}
				className="pointer-events-none absolute z-50 border border-white/15 bg-transparent shadow-[0_0_0_5000px_#121213]"
			/>
			{children}
		</div>
	);
};

export default SceneBoard;
