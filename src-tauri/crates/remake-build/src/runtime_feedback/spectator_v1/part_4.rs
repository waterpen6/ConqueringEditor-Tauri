use super::super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/GameplayRulesInternal.h", before: &[r############"struct LlmRole { std::string background,persona,portrait,commanderName; };
struct LlmRules { bool enabled=false,alliesEnabled=true; int narrativeChars=0; LlmRole role; std::map<std::string,LlmRole> countries; };
struct Scenario { int map=0; std::set<std::string> enabled; std::map<std::string,Amounts> stocks; Yields yields; std::map<int,std::map<std::string,int>> buildings; Group victory,great; LlmRules llm; };
struct Layout { int x=16,y=68,width=540,row=28,icon=22,columns=3; };
struct ResourceDisplay { int x=0,y=0,width=230,height=25,font=13,icon=16,gap=2,columns=0,row=0; std::string numberAlign="left"; };
"############], after: r############"struct LlmRole { std::string background,persona,portrait,commanderName; };
struct LlmRules { bool enabled=false,alliesEnabled=true; int narrativeChars=0; LlmRole role; std::map<std::string,LlmRole> countries; };
struct Scenario { int map=0; bool spectator=false; std::set<std::string> enabled; std::map<std::string,Amounts> stocks; Yields yields; std::map<int,std::map<std::string,int>> buildings; Group victory,great; LlmRules llm; };
struct Layout { int x=16,y=68,width=540,row=28,icon=22,columns=3; };
struct ResourceDisplay { int x=0,y=0,width=230,height=25,font=13,icon=16,gap=2,columns=0,row=0; std::string numberAlign="left"; };
"############ },
];
