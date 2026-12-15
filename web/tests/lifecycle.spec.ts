import { randomUUID } from 'node:crypto';
import { expect, test } from '@playwright/test';

test('create a draft from a template, publish, report, and revoke across browser contexts',async({page,browser})=>{
  const email=randomUUID()+'@example.test';
  const password='Browser lifecycle test only.';
  await page.goto('/');
  await expect(page.getByRole('heading',{level:1})).toHaveText('A web page with an end date.');
  await expect(page.frameLocator('iframe[title="GhostPage preview"]').getByRole('heading',{name:'Studio open day'})).toBeVisible();
  await page.getByRole('button',{name:'Simulate expiry'}).click();
  await expect(page.getByText('This page is no longer available.')).toBeVisible();
  await page.getByRole('link',{name:'Browse templates'}).click();
  await page.getByRole('link',{name:/product launch/i}).click();
  await expect(page.frameLocator('iframe[title="GhostPage preview"]').getByRole('heading',{name:'Field Notes is out'})).toBeVisible();
  await page.getByLabel('Title',{exact:true}).fill('Launch for browser QA');
  await page.getByRole('link',{name:'Create an account'}).click();
  await page.getByLabel('Email',{exact:true}).fill(email);
  await page.getByLabel('Password',{exact:true}).fill(password);
  await page.getByRole('button',{name:'Create account'}).click();
  await expect(page.getByLabel('Title',{exact:true})).toHaveValue('Launch for browser QA');
  await page.getByRole('button',{name:'Publish page'}).click();
  await expect(page.getByRole('status').filter({hasText:'Your page is live.'})).toBeVisible();
  const link=await page.locator('a.public-url').getAttribute('href');
  expect(link).toBeTruthy();
  const visitor=await browser.newPage({baseURL:page.url()});
  await visitor.goto(link!);
  await expect(visitor.getByRole('heading',{name:'Launch for browser QA'})).toBeVisible();
  await visitor.getByRole('link',{name:'Report this page'}).click();
  await visitor.getByLabel('Reason').selectOption('other');
  await visitor.getByLabel('What happened?').fill('Disposable browser test report.');
  await visitor.getByRole('button',{name:'Submit report'}).click();
  await expect(visitor.getByText('Report submitted for review.')).toBeVisible();
  await visitor.goto('/login');
  await visitor.getByLabel('Email',{exact:true}).fill(email);
  await visitor.getByLabel('Password',{exact:true}).fill(password);
  await visitor.getByRole('button',{name:'Log in',exact:true}).click();
  await expect(visitor.getByRole('heading',{name:'My pages'})).toBeVisible();
  await visitor.getByRole('link',{name:/Launch for browser QA/}).click();
  await expect(visitor.getByLabel('Title',{exact:true})).toHaveValue('Launch for browser QA');
  await page.getByRole('button',{name:'Revoke link'}).click();
  await page.getByRole('button',{name:'Revoke now'}).click();
  await expect(page.getByText('Link revoked.')).toBeVisible();
  expect((await visitor.goto(link!))?.status()).toBe(410);
  await expect(visitor.getByRole('heading',{name:'This page is no longer available.'})).toBeVisible();
  await visitor.close();
});

test('marketing and local editor fit a narrow viewport',async({page})=>{
  await page.setViewportSize({width:390,height:844});
  await page.goto('/');
  await expect(page.getByRole('link',{name:'Create a page'})).toBeVisible();
  expect(await page.evaluate(()=>document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
  await page.goto('/editor');
  await page.getByRole('button',{name:'Mobile preview'}).click();
  await expect(page.frameLocator('iframe[title="GhostPage preview"]').getByRole('heading',{name:'Untitled page'})).toBeVisible();
  expect(await page.evaluate(()=>document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
});

test('the Google button starts a browser-bound authorization flow',async({page})=>{
  test.skip(process.env.GHOST_TEST_GOOGLE!=='1','Run against a test server with Google enabled.');
  await page.route('https://accounts.google.com/o/oauth2/v2/auth?**',route=>route.fulfill({status:200,body:'OAuth navigation captured'}));
  await page.goto('/login');
  await page.getByRole('button',{name:'Continue with Google'}).click();
  await expect(page).toHaveURL(/^https:\/\/accounts\.google\.com\/o\/oauth2\/v2\/auth\?/);
  const outbound=new URL(page.url());
  expect(outbound.searchParams.get('code_challenge_method')).toBe('S256');
  expect(outbound.searchParams.get('scope')).toBe('openid email');
  expect(outbound.searchParams.get('client_secret')).toBeNull();
});
