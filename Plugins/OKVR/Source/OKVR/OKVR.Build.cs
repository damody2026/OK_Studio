using UnrealBuildTool;

public class OKVR : ModuleRules
{
	public OKVR(ReadOnlyTargetRules Target) : base(Target)
	{
		PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;
		PublicDependencyModuleNames.AddRange(new string[] { "Core", "CoreUObject", "Engine", "InputCore", "Slate", "SlateCore", "UMG" });
		PrivateDependencyModuleNames.AddRange(new string[] { "HeadMountedDisplay", "EnhancedInput", "RenderCore", "RHI", "Json" });
	}
}
