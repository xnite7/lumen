#import <Foundation/Foundation.h>

NS_ASSUME_NONNULL_BEGIN

/// Does `work`. Some of iOS closes the app when it's unhappy (an Objective-C exception, which Swift can't catch):
/// here it comes back as words instead. nil = it went fine.
FOUNDATION_EXPORT NSString *_Nullable CouchSafely(void (NS_NOESCAPE ^work)(void));

NS_ASSUME_NONNULL_END
