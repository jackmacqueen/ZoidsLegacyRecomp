/*
 * TEMPORARY battle stubs. The real RunBattle now comes from the decomp
 * (game/modes/run_battle.c); these empty functions stand in for callees that
 * are not ported yet. Remove each as the real function is compiled.
 */
int PrepareBattleDeckCommandData(int a) asm("func_080C25DC");
void AnimateBattleCombinationDeparture(unsigned char a) asm("func_080C2DD0");
void AnimateBattleCombinationArrival(unsigned char a) asm("func_080C3050");
void ExecuteBattleDeckCommand(unsigned char a) asm("func_080C35C4");
void PresentQueuedBattleEffectResults(int a) asm("func_080C5DB4");
void ProcessBattleOutcomeAndRewards(int a) asm("func_080C7190");
void ShowBattleUnitStatusViewer(int a, unsigned char b) asm("func_080C8538");
void RollBattleActionOutcomes(void) asm("func_080E9998");
void ApplyBattleAuxiliaryPilotEffects(unsigned char a, unsigned char b) asm("func_080EA408");

int PrepareBattleDeckCommandData(int a) { (void)a; return 0; }
void AnimateBattleCombinationDeparture(unsigned char a) { (void)a; }
void AnimateBattleCombinationArrival(unsigned char a) { (void)a; }
void ExecuteBattleDeckCommand(unsigned char a) { (void)a; }
void PresentQueuedBattleEffectResults(int a) { (void)a; }
void ProcessBattleOutcomeAndRewards(int a) { (void)a; }
void ShowBattleUnitStatusViewer(int a, unsigned char b) { (void)a; (void)b; }
void RollBattleActionOutcomes(void) {}
void ApplyBattleAuxiliaryPilotEffects(unsigned char a, unsigned char b) { (void)a; (void)b; }
