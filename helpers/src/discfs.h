/* discfs's commands (discfs.c): each takes argc/argv with argv[0] the command's name. */
#ifndef DISCFS_H
#define DISCFS_H

int cdprobe_main(int argc, char **argv); /* probe, unlock, eject, close: cdprobe.c */
int udffs_main(int argc, char **argv);   /* udf: udffs.c */
int cddafs_main(int argc, char **argv);  /* cdda: cddafs.c */

#endif
