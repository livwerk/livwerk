import { brand } from '~/brand'

export function useSeo(title: MaybeRefOrGetter<string>, description: MaybeRefOrGetter<string>, image = '/og.png') {
  useHead({ title })
  useSeoMeta({
    description,
    ogTitle: title,
    ogDescription: description,
    ogType: 'website',
    ogSiteName: brand.name,
    ogImage: brand.site + image,
    twitterCard: 'summary_large_image',
  })
}
