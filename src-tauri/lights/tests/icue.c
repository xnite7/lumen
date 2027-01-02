/* A pretend iCUE: a keyboard (two rows of ten), a mouse and a fan. Written against Corsair's own header's shapes. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#include <windows.h>
/* (C's own getenv there only knows what was set before the program started) */
static const char *env(const char *k) { static char b[1024]; return GetEnvironmentVariableA(k, b, sizeof b) ? b : 0; }
#else
#define env getenv
#endif
typedef struct { int type; char id[128], serial[128], model[128]; int ledCount, channelCount; } Device;
typedef struct { unsigned id; double cx, cy; } Place;
typedef struct { unsigned id; unsigned char r, g, b, a; } Colour;
typedef struct { int state; int versions[9]; } Changed;
static void (*said)(void *, const Changed *);
static void *ctx;
static int sets, priority;
static void state(int s) { Changed c = {s, {4, 0, 84, 4, 0, 84, 5, 20, 0}}; if (said) said(ctx, &c); }
int CorsairConnect(void (*f)(void *, const Changed *), void *c) {
  if (env("ICUE_NO")) { said = f; ctx = c; state(4); return 0; }
  said = f; ctx = c; state(2); state(6); return 0;
}
int CorsairDisconnect(void) { FILE *f = fopen(env("ICUE_OUT"), "a"); fprintf(f, "bye %d %d\n", sets, priority); fclose(f); said = 0; return 0; }
int CorsairSetLayerPriority(unsigned p) { priority = p; return 0; }
int CorsairGetDevices(const int *mask, int max, Device *d, int *n) {
  if (*mask != -1 || max < 3) return 4;
  const char *names[] = {"K70 RGB PRO", "M65 RGB ULTRA", "iCUE LINK QX120"}; int kinds[] = {1, 2, 0x20}, leds[] = {20, 2, 4};
  for (int i = 0; i < 3; i++) { memset(d + i, 0, sizeof *d); d[i].type = kinds[i]; sprintf(d[i].id, "id-%d", i); strcpy(d[i].model, names[i]); d[i].ledCount = leds[i]; }
  *n = 3; return 0;
}
int CorsairGetLedPositions(const char *id, int max, Place *p, int *n) {
  int k = id[3] - '0', c[] = {20, 2, 4};
  if (strncmp(id, "id-", 3) || max < 20) return 4;
  for (int i = 0; i < c[k]; i++) { p[i].id = k * 1000 + i; p[i].cx = (i % 10) * 19.0; p[i].cy = (i / 10) * 19.0; }
  *n = c[k]; return 0;
}
int CorsairSetLedColors(const char *id, int n, const Colour *c) {
  sets++;
  FILE *f = fopen(env("ICUE_OUT"), "a"); fprintf(f, "%s", id);
  for (int i = 0; i < n; i++) fprintf(f, " %u:%d,%d,%d,%d", c[i].id, c[i].r, c[i].g, c[i].b, c[i].a);
  fprintf(f, "\n"); fclose(f); return 0;
}
