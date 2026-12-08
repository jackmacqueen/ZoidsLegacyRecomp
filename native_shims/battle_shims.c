/*
 * TEMPORARY battle stubs. The real RunBattle now comes from the decomp
 * (game/modes/run_battle.c); these empty functions stand in for callees that
 * are not ported yet. Remove each as the real function is compiled.
 */
int PrepareBattleDeckCommandData(int a) asm("func_080C25DC");
void ExecuteBattleDeckCommand(unsigned char a) asm("func_080C35C4");

int PrepareBattleDeckCommandData(int a) { (void)a; return 0; }
void ExecuteBattleDeckCommand(unsigned char a) { (void)a; }
