/* glibc 2.43 and 2.44 brought new versions of these functions, without the error handling of the 1980s. A program that is
 * linked against them starts on no system that is older. The first versions give the same results, so they are taken:
 * the linker's --wrap=NAME sends every call of NAME to __wrap_NAME. The PKGBUILD reads the names from the lines below. */
#define OLD(name, type, args, call)                      \
	__asm__(".symver first_" #name "," #name "@GLIBC_2.2.5"); \
	extern type first_##name args;                   \
	type __wrap_##name args { return first_##name call; }

OLD(acosf, float, (float x), (x))
OLD(acoshf, float, (float x), (x))
OLD(asinf, float, (float x), (x))
OLD(atan2f, float, (float y, float x), (y, x))
OLD(cosh, double, (double x), (x))
OLD(coshf, float, (float x), (x))
OLD(sinh, double, (double x), (x))
OLD(sinhf, float, (float x), (x))
