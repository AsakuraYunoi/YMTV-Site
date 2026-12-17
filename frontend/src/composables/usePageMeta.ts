import { toValue, watchEffect, type MaybeRefOrGetter } from 'vue'

export function usePageMeta(
  title: MaybeRefOrGetter<string>,
  description: MaybeRefOrGetter<string>
) {
  watchEffect(() => {
    const resolvedTitle = toValue(title)
    const resolvedDescription = toValue(description)
    document.title = `${resolvedTitle} | 育明电视台 YMTV`
    const descriptionTag = document.querySelector<HTMLMetaElement>('meta[name="description"]')
    if (descriptionTag) descriptionTag.content = resolvedDescription
    const ogTitle = document.querySelector<HTMLMetaElement>('meta[property="og:title"]')
    if (ogTitle) ogTitle.content = `${resolvedTitle} | 育明电视台 YMTV`
    const ogDescription = document.querySelector<HTMLMetaElement>('meta[property="og:description"]')
    if (ogDescription) ogDescription.content = resolvedDescription
  })
}
