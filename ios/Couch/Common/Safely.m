#import "Safely.h"

NSString *CouchSafely(void (NS_NOESCAPE ^work)(void)) {
    @try {
        work();
        return nil;
    } @catch (NSException *e) {
        return e.reason ?: e.name;
    }
}
